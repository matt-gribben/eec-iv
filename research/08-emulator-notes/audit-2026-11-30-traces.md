# Audit traces, 2026-11-30: 8065 0x1B, DIV remainder, FE before SKIP, 8065 reset state, 0x18/0x1C

**Date:** 2026-11-30. **Labels:** FACT / INFERENCE / UNKNOWN (AGENTS.md research rule).
**Scope:** five questions from the deep-dive audit (`emulator/docs/deep-dive-audit-2026-11-30.md`).
Research only. No emulator source was changed.

**Sources** (local PDFs, cited by printed page and PDF page; OCR text was checked against
`pdftoppm` page images wherever a table or a bit value mattered):
- HWREF: Ford, *EEC-IV Custom Integrated Circuits Architecture and Hardware Reference*,
  `research/10-sources/8065/EEC-IV-Custom-IC-Architecture-Hardware-Reference.pdf` (534 pp).
- SWMAN: Ford, *EEC-IV Software Manual*, `research/10-sources/8065/EEC-IV-Software-Manual.pdf` (490 pp).
- C196: Intel, *8XC196Kx, Jx, CA Microcontroller Family User's Manual*, order 272258-002,
  `research/10-sources/8096_user_manual.pdf`. This is MCS-96 context only, not an 806x authority.
  (`MCS96.pdf` has no text layer and was not used.)
- ROM evidence: images under `research/09-calibrations/**` (200 `.bin` files; 196 load:
  116 are 8061 and 80 are 8065; 3 x 90,112-byte images and one 12ND image that needs a bank map
  do not load). Code addresses are given as `bank:addr` on the 8065 and `addr` on the 8061.

**Method (corpus scans).** A scratch crate linked to `eec-emu` at the working tree of
2026-11-30 (branch `audit-fixes-a`). For every image it runs the emulator's own code walker
(`identity::code_map`: recursive descent from reset and vectors, with call-argument sandboxing
and, on the 8065, every bank via `identity65`) and decodes every reached instruction start. It
then reports:
(a) every DIV and MUL with its destination size and alignment;
(b) every reached instruction carrying an FE prefix that is not MUL or DIV (8065 ALT forms are
excluded; the decoder already tells them apart);
(c) every 8065 instruction naming 0x18, 0x19, 0x1B, 0x1C or 0x1D directly, with its role (read,
write, read-modify-write, bit test) and the 5 instructions after each 0x1B read.
Separately, a raw scan decodes at **every byte offset** from 0x2000 to 0xFFF7 in every bank, to
show how many byte patterns the reachability filter removes. The source is in the appendix.
Interesting hits were then read in context with `eec-dis` (release build, same tree).
Limits: the walker can miss code (indirect jumps it does not resolve) and can produce a few
false starts. The two false starts found are named below.

---

## Summary

| # | Question | Answer | Label |
|---|---|---|---|
| 1 | 0x1B b4-b0 | Count of slots #0-#29 that are **empty and unreserved**. An auto-load into a slot decrements it, and so does reserving a slot. Executing or clearing an unreserved slot increments it | FACT (HWREF 6-39, 6-42) |
| 1 | 0x1B b5 | Full/empty flag of the slot that 0x1F b4-b0 selects. Readable in manual-load mode only | FACT (HWREF 6-39) |
| 1 | 0x1B b6 | 1 = the last reset was a watchdog reset. Any read clears it. Powered from KAVDD | FACT (HWREF 6-39, 6-85; SWMAN A-2) |
| 1 | 0x1B b7 | R latch, read/write. It is a **level**, not a one-shot: while it is 1, every slot write (manual write, or auto-load transfer) reserves the slot written, until software clears the bit. It reserves no fixed number of slots and no fixed slots. Slots #30/#31 are always reserved. Only a reset clears a reservation | FACT (HWREF 6-39, 6-44, 6-45) |
| 1 | 0x1B reset value | 0x1E (0x5E after a watchdog reset). HWREF also prints 0x1A in two places (conflict C2, resolved as 0x1E in silicon.md) | FACT + resolved CONFLICT |
| 1 | Corpus | 78 of 80 8065 images **set the R bit and reserve slots in manual-load mode**: every production image. 62 use RMW `orb/an2b R1b`, and 16 NGIC9/NGICA/N9XJ6/N9XL1 images use plain writes. The other two are the sfr-0x100 test programs. NGIC9 also rewrites a reserved slot on every tick. Strategies test only b6. One image (MPAL6) saves the whole byte; what reads the saved copy is UNKNOWN | FACT (ROM) |
| 2 | DIV remainder | DIVB: the dividend is the word at Rb, the quotient goes to Rb and the remainder to Rb+1. DIVW: the dividend is the double word at Rb, the quotient goes to Rb..Rb+1 and the remainder to Rb+2..Rb+3. Rb must be even (DIVB) or a multiple of 4 (DIVW). Ford calls alignment "an operational requirement" and does not say what happens otherwise | FACT (SWMAN, HWREF); misaligned behaviour UNKNOWN |
| 2 | Corpus | 0 reached DIV with a destination of 0xFF (byte form), 0xFE/0xFF (word form) or any misaligned destination, out of 11,321 DIVs in 196 images (1 walker false start) | FACT (scan) |
| 3 | FE before a non-MUL/DIV opcode | 8061: "it performs no operation upon execution"; the next opcode runs normally. 8065: not stated (ALT only for stack opcodes). So `FE 00 xx` = no-op, then SKIP, which skips xx: execution resumes at FE+3 | FACT (8061, HWREF 5-56); INFERENCE (8065) |
| 3 | Corpus | 0 reached occurrences in 196 images. The raw byte patterns (FE 00: 503 on the 8061, 2,600 on the 8065) are all data or operand bytes | FACT (scan) |
| 4 | 8065 IRQ registers at reset | "not cleared and are in an indeterminate state" (6-78) and "Not Cleared ... Must be software cleared" (Table 6-23). The citation in `periph65.rs:13` is correct | FACT |
| 4 | Power-on vs warm | HWREF gives one "8065 reset" for the RESET pin and the watchdog, with one table of values. It distinguishes the two only for 0x1B b6, the RAM contents (indeterminate only after power is first applied) and the watchdog cause. The interrupt registers and the HSI FIFO get no such distinction | FACT; reading "Not Cleared" as "kept across a warm reset" is INFERENCE |
| 5 | 0x18 word | HSO state HSO0-HSOF, **word read only**; writes are not stored. The high byte is **HSO8-15, not LSI byte C**. The ROM confirms it: the same `ldw R4c,R18` check is in 14 strategy folders, and CVAF1, RZASA and KMAK6 (read in full) pair 0x18 bits 8/9 with HSO pending bits 8/9 and channel numbers 8/9 | FACT (HWREF 6-15, 6-40; ROM) |
| 5 | 0x1C word | Time/count read register, word read only. Writes are not stored. It is cleared at reset and loaded only by a manual-load slot read. Reads 0x0000 until then | FACT (HWREF 6-15, 6-40, 6-43, Table 6-23) |

Emulator deltas found (current tree): 0x1B b4-b0 is a constant, b5 and b7 are not modelled, and
the write of b7 is dropped. The CAM has no reservation and no manual-load write path, although the
corpus uses both. The 0x18 word read puts LSI byte C in the high byte. Writes to 0x1C/0x1D (word)
and to byte 0x1C are stored and read back. The 8061 SKIP after FE resumes one byte early. Both
cores leave the remainder address of a misaligned DIV undefined in different ways.
Details and recommended behaviour follow.

---

## Q1. 8065 SFR 0x1B, HSO used slot count and reset status

### 1.1 What HWREF says

**Field definition.** HWREF 6-5.9.1.4 and Table 6-14 / Figure 6-14, p. 6-39 (PDF 171; read
from the page image):
- "The 8-bit HSO used slot count register (^001B) enables software to: determine the number of
  empty unreserved time slots available for the CAM auto-load mode, determine if a time slot is
  full or empty of data, and write-reserve a time slot. This register can be written and read using
  a byte reference only. Following an 8065 reset, the register is set to 00011110₂."
- **b0-b4**: "the number ... of **empty unreserved** time slots available for CAM auto-load mode
  write operations. A write-reserved time slot assumes a full status for determining the number of
  slots available. There are only 30 time slots (slot #0 thru slot #29) available for auto-load mode
  write operations since slots #30 and #31 are permanently hardwired write-reserved. Bits 0 thru 4
  can only be read; writing to them has no affect." Figure: 00000 = no slots available,
  11110 = all 30 available.
- **b5**, time slot full/empty status bit: "indicates whether the time slot selected by b0 thru b4 of
  the HSO slot select register is full or empty ... Writing zeros to a time slot will not clear it but
  fill it ... This bit is cleared for a slot only when: the command in that slot is executed, the
  slot is cleared by bit 5 (Time Slot Clear bit) of the HSO slot select register, or the 8065 is
  reset. This bit can only be read in the manual-load mode; writing to it has no affect."
- **b6**, watchdog timer reset status indicator: 1 = the reset was caused by a watchdog overflow,
  0 = power-up reset.
- **b7**, time slot write reservation bit ("R" bit): "When this bit is set, it sets a
  write-reservation flag for the slot on the next data write of the slot. When this bit is cleared,
  it performs no operation and will not clear a slot's write-reservation flag. A time slot
  write-reservation flag can only be cleared on an 8065 reset. This bit must be cleared immediately
  after all designated slots have been write-reserved; otherwise, any undesignated slot will be
  write-reserved following any CAM write or clear time slot operation thereafter."
- Figure 6-14 access legend: b0-b4, b5 and b6 are "R"; **b7 is "R/W"**. "NOTE: R = READ; W = WRITE.
  ONLY BIT 7 CAN BE WRITTEN; ALL OTHER BITS ON WRITE ARE DON'T CARE."

**Counting.** HWREF 6-5.9.2.2, p. 6-42 (PDF 174): "When data is loaded into a time-slot in the
auto-load mode, it decrements bits 0 thru 4 in the used CAM time-slot count register. Bits 0 thru 4
... are incremented when an unreserved time-slot is automatically emptied following the execution of
its data, or cleared by software in the manual-load mode." Auto-load goes into "the first available
empty unreserved time-slot" that the carousel pointer reaches.

**Reservation procedure.** HWREF 6-5.9.2.3, p. 6-44 (PDF 176): "A time-slot is reserved only after
data has been written into the desired location with bit 7 (write reservation bit) set ... When data
is written into the specified time-slot from the holding registers, the write reservation flag of
that slot is set. Once a write-reservation flag is set, it can only be cleared on an 8065 reset."
6-5.9.2.4, p. 6-45 (PDF 177): "If bit 7 of the used CAM time-slot count register is not cleared,
each data entry into the CAM **in the auto-load mode** will write-reserve the written time-slot
preventing it from being loaded in the auto-load mode, thereafter, until the 8065 is reset."
6-5.9.2.1, p. 6-41 (PDF 173): each slot has a write-reservation flag and a full/empty flag (the
full/empty flag applies to TS#0-#29 only). Note to 6-5.9.2.3, p. 6-44 (PDF 176): "All time-slots
that are write-reserved count as full time-slots for the setting of bit 0 in register ^000A
regardless of whether or not the slots contain data."

**Watchdog bit.** HWREF 6-5.17.3, p. 6-85 (PDF 217): b6 is set by a watchdog time-out and cleared
by an external hardware reset. "This bit also is cleared following a read of the HSO used slot count
register." b6 is powered from KAVDD and all other bits from VDD. b6 is cleared whenever VDD is more
than ±1.5 V from KAVDD. It is "unknown" only when both supplies start low. Setting or clearing it is
inhibited while the 8065 is held in reset. SWMAN Table A-2 note 1, p. A-2 (PDF 462): even the SKR4
pseudo-opcodes (04/14/C1/C5) that read and discard a byte "will clear the watchdog timer reset
status bit (bit 6)" when they read 0x1B. So **every read clears b6, including the read of a
read-modify-write instruction** (INFERENCE for RMW: a read is a read; HWREF gives no exception).

**Reset value: CONFLICT C2 (already resolved).** 6-39 (PDF 171) and Fig 6-14 give 00011110₂ = 0x1E.
6-5.9.10, p. 6-49 (PDF 181, read from the page image) and Table 6-23, p. 6-88 (PDF 220) print
00011010₂ = 0x1A, while saying that all of slots #0-#29 are available, which 0x1A (26) contradicts.
`io-timing/reports/silicon.md` C2 resolves it as **0x1E, and 0x5E after a watchdog reset** (pocket
guide B3 agrees). Nothing new here changes that.

**Citation correction.** `io-timing/reports/silicon.md` line 196 cites "Table 6-21 (PDF 215)" for
"0x1B b4-b0 = free unreserved slots". Table 6-21 is the **I/O status register (0x0A)** table. The
0x1B field definition is Table 6-14 / Figure 6-14 (PDF 171), and the counting rule is 6-5.9.2.2
(PDF 174), which silicon.md also cites. `io-timing.md` §3.3 (line 454: "set bit 7, then write the
slot ... Clear bit 7 afterwards or every later write reserves its slot") is correct.

### 1.2 Answers to the specific points

- **b4-b0 counts empty AND unreserved slots** among #0-#29 (FACT, 6-39). An auto-load into an
  unreserved slot decrements it (FACT, 6-42). A reserved slot always counts as not available,
  whether it holds data or not (FACT, 6-39). The holding buffer is not counted (INFERENCE: the
  definition counts time slots only).
- A **manual-load write into an empty unreserved slot**: 6-42 mentions only the auto-load
  decrement, but under the Table 6-14 definition the slot is no longer empty, so the count drops
  (INFERENCE from the definition; the HWREF text does not mention this case).
- **Executing a reserved slot's command** empties it (F flag clears) but leaves it reserved, so the
  count does not change (FACT: "incremented when an *unreserved* time-slot is ... emptied").
- **b7 on write**: a level-sensitive latch. While it is 1, the flag is set on each slot written:
  a manual write (6-44), an auto-load transfer (6-45), and per Table 6-14 also "any ... clear time
  slot operation". The clear case is the literal reading of 6-39; whether a clear really sets the flag
  is UNKNOWN. It reserves as many slots as are written while it is 1, and no slot in particular.
  Slots #30/#31 are hardwired as reserved. Reservations are cleared only by a reset (FACT).
- **b6, b5**: as above. b5 in auto-load mode is UNKNOWN ("can only be read in the manual-load
  mode"). b5 for slots #30/#31 is UNKNOWN (their full/empty flags do not exist, 6-41).
- **Read/write per bit**: R: b0-b5 and b6; R/W: b7. Byte references only. Table 6-5 (PDF 147)
  lists 0x1B as "B" for both read and write.

### 1.3 Corpus (8065, 80 images, reached code)

Every reached instruction naming 0x1B directly (counts are instruction sites summed over images):

| Use | Sites | Images / families | Reading |
|---|---|---|---|
| `jnb B6,R1b` (watchdog cause) | 44 | CVAF1, CVAE7, CRAJ0, JCOL, MPAL6, RVAF3, RVAFB, RYAF0, RYAK1, RYAL0 (`8:214d`, one image `8:2636`/`8:24d7`); NGIC9, NGICA, N9XJ6, N9XL1 (`8:25ee`) | b6 only. CVAF1 (Drosos_Stock `8:2145-2153`) copies it into RAM 0x6A8 bit 5 in its reset path, at a lower address than its RMW reservation code (`8:21d8`); that the test runs first is INFERENCE from the straight-line init |
| `orb R1b,80` ... `an2b R1b,7f` (RMW set and clear of R) around a reservation loop | 124 | P3M (`8:20e4/20f1`), CDAN4 / CDAN6 / CQAB1 (`8:212f/2144`), CVAF1 family and MPAL6 (`8:21d8/21ed`), ATAFF RUTH, RZASA, RZAU1 (`8:21c5/21da`), PYAF2 (`8:21cf/21e4`), CCAQA (`8:2148/215c`), KMAK6 (`8:eeb0/eebc`) | b7 written. The read side of the RMW clears b6, and its other bits are don't-care on write |
| `ldb R1b,80` / `ldb R1b,R0` pairs | 192 | NGIC9, NGICA, N9XJ6, N9XL1 (init `8:2852/2867` and others; tick `8:3231/3243`) | b7 written |
| `clrb R1b` | 62 | most of the RMW families (e.g. CQAB1 `8:23de`, RUTH `8:23e4`, P3M `8:65e3`) | b7 cleared |
| `ldb R44,R1b` then stored | 1 | **MPAL6 Roger_Stock `8:21f6`**: read right after the reservation loop and `an2b R1b,7f`, stored by `stb R44,[Rd2+64]` (Rd2 = 0x280 after `scall 23da`, so RAM 0x2E4) | Whole byte saved. Because the earlier RMW reads already cleared b6, the saved byte effectively carries b4-b0 (and b5). No reader of 0x2E4 was found by a linear search for `[Rd2+64]`, `[R0+2e4]` in banks 0/1/8/9: consumer **UNKNOWN** |
| `ldw R48,R1b` | 29 | CVAF1 family `0:4c8b` etc., RZASA/RZAU1 `0:60f5` | **Not an SFR read** (INFERENCE): a word-direct reference with A0 = 1 selects the odd RAM bank (HWREF Table 6-6, PDF 150; the emulator's default `WordDirectA0::SelectsOddBank`, FACT per `bus65.rs:55-61`). So this reads word 0x11A, and the code around it (`ml2w R48,R2f; shldw R48,2; ad2w R4a,[R0+1722]`) is a RAM-variable computation |
| `sb3w R44,R1b,[R0+74]` | 1 | test program `0x100_v002 8:2502` | deliberate odd-word test, not production |

The slot reservation loop. FACT from listings: P3M `8:20d2-20f1`, MPAL6 `8:21c6-21ed` and CDAN4
FTE1 `8:211d-2144` all do the same:
1. Set 0x1F = 0x40 + n (manual load, slot n).
2. Load time = R6 + 3 and command = n.
3. `orb R1b,80`, then `orb R1f,80` (write the slot).
4. Step n down: P3M reserves slots 15..0; MPAL6 and CDAN4 step by 2 with a skew.
5. Finally `an2b R1b,7f`.

NGIC9 12AF reserves at `8:284c-286a`. Its tick at `8:322b-3246` writes reserved slot 0 in manual
mode on every pass:
1. `ldb R1f,40; ldb R1b,80`.
2. Time = Rb8, command 0x96.
3. `ldb R1f,c0`, wait, then clear both registers.
(`io-timing/runs/eecv-crystal.txt` lines 96-109.)

**No reached code tests b5 or uses b4-b0 in a branch.** The one consumer of b4-b0 is MPAL6's
saved copy, whose reader is UNKNOWN. So the constant 0x1E the emulator returns today changes no
traced decision. It is still wrong as a behaviour, and the reservations it does not model change
the CAM's capacity: P3M leaves 14 auto-load slots, not 30.

**This contradicts an emulator doc claim.** `periph65.rs:167-169` says manual-load slot reads and
writes "are not used by any traced family (INFERENCE from the census)". The table above shows
manual-load **writes** with reservation in P3M, CDAN4/6, CQAB1, CVAF1, MPAL6, ATAFF, RZASA, PYAF2,
CCAQA, KMAK6 and the NGIC9 family (FACT, addresses above). No manual-load **read** of 0x1C was found
(see Q5).

### 1.4 Recommended emulator behaviour (0x1B and the CAM state behind it)

State:
- per slot #0-#29: `full`, `reserved`;
- slots #30/#31: always reserved;
- latch `r` (b7);
- `watchdog_reset_flag` (b6).

1. **Byte read** returns:
   - b4-b0 = `count(i in 0..30 : !full[i] && !reserved[i])` (FACT);
   - b5 = `full[sel]` where `sel = 0x1F & 0x1F`, in manual-load mode (FACT). In auto-load mode,
     and for sel ≥ 30, the value is UNKNOWN; return the same expression and label it;
   - b6 = the watchdog flag (FACT);
   - b7 = `r` (FACT, Fig 6-14 R/W).
   Side effect: clear b6 on every read, including RMW and the SKR opcodes (FACT / INFERENCE for RMW,
   as today). A debugger peek must not clear it.
2. **Byte write**: `r = v & 0x80` (FACT). The other bits are ignored.
3. **Word reference**: Table 6-5 says byte only. Keep whatever the general odd-word rule does, and
   do not invent word semantics.
4. **CAM operations** while `r` = 1: a manual-load write (0x1F b7 written as 1 in manual mode) and an
   auto-load transfer from the holding buffer each set `reserved[slot]` for the slot written (FACT).
   A manual-load clear (0x1F b5) with `r` = 1 also sets it (INFERENCE, literal Table 6-14).
5. **Auto-load target**: the first slot the carousel reaches that is `!full && !reserved` (FACT).
   With none, the buffer waits (FACT).
6. **IOS (0x0A) b0** = every slot #0-#29 is `full || reserved`, or the buffer is full (FACT, 6-44
   note and Table 6-21).
7. **Reset (RESET pin or watchdog)**: all `full` and `reserved` cleared, `r` = 0; b6 = 1 for a
   watchdog reset and 0 for an external reset. So the register reads 0x1E or 0x5E (FACT, C2
   resolved). At power-up with KAVDD also starting low, b6 is UNKNOWN (6-85); 0 is the natural
   choice.
8. The manual-load write path (0x1F b6 = 1, b7 written 1 → the holding buffer goes into slot
   `sel`, overwriting it) is needed for 7 above to have anything to reserve. It is the same
   mechanism the corpus's init loops and NGIC9's tick use (FACT, §1.3).

**Status (2026-11-30, branch `cam-reservation`):** items 1, 2, 4, 5, 6 and 8 are built in
`periph65.rs` (`Cam65::slot_status`, `write_select`, `load`, `full`) and `bus65.rs` (0x1B read and
write). Simplifications, labelled in the code:
- a manual write or clear applies at the 0x1F write, not when the carousel reaches the slot;
- with an empty buffer, a manual write writes nothing;
- slots #30/#31 are not modelled;
- a manual-load slot read (the 0x1C latch) is not built.
`eec_v_ios::p3m_boot_reserves_slots_15_to_0` checks P3M's own boot loop through the emulator.

**Effect on the corpus** (`tests/eec_v_verdict.rs`, a bare 2M-instruction boot with no plant):
- Only the NGIC9 / NGICA / N9X family moves.
- **N9XL1** (`WANA AU1 (N9XL1N6).bin`) goes from `hlos-entered` to `watchdog-reset`. FACT, traced in the emulator:
  - It reserves 15 slots. Each reservation is wrapped in `pushp; di`, waits for IOS b7, then selects the slot, sets R and writes:
    - `8:2894-28b2`: slots 2-13;
    - `8:31bc-31d7` (the tick): slot 0;
    - `8:4c49-`: slot 1;
    - `8:741f-`: slot 18.
  - That leaves 15 auto-load slots. By step ~249,000 they hold 12 "clear HSO0" commands (cmd 0x00) at times spread over the whole 16-bit timer turn, plus three HSOF commands. The 16th command waits in the buffer.
  - The tick's `jb B7,Ra,31bc` then spins until the watchdog fires.
- **UNKNOWN:** why the strategy queues those HSO0 clears with no engine turning, and whether a plant (crank, injector feedback) stops it. This is open, to trace before N9XL1 is called healthy; the job is `emulator/docs/plans/n9xl1-hso-pileup.md`.
- With the former 30 slots the commands fitted. That model was wrong for this image, because the reservations are the ROM's own.
- **RUTH** loses no command (`Cam65::overwritten` = 0 through the sound test's drive). It reserves 12 slots (mask 0x00aa5555). Its run shifts only because the commands land in different slots, so same-count matches execute in a different order.

Open: b5 outside manual mode; whether a clear with R set reserves (UNKNOWN); MPAL6's consumer of
0x2E4 (UNKNOWN). These are settled by silicon: reserve slot k, then read 0x1B in auto-load mode and
in manual mode with 0x1F = k, before and after k's command fires.

---

## Q2. DIV/DIVB remainder at the top of the register file

### 2.1 Documents

- **DIVB** (SWMAN p. 3-62, PDF 104): "divides a 16-bit 'B' operand (dividend) by an 8-bit 'A'
  operand (divisor) ... The final 8-bit quotient is returned to the 'B' operand low byte location
  and the 8-bit remainder (always positive) is returned to the 'B' operand high byte location."
  Operation: "(Rb Low Byte) ← Quotient; (Rb High Byte) ← Remainder". FACT.
- **DIVW** (SWMAN p. 3-64, PDF 106): 32-bit dividend in "Rbb"; "(Rbb Low Word) ← Quotient; (Rbb High
  Word) ← Remainder". FACT. HWREF repeats it in the 8061 instruction summary note 14, PDF 114
  ("quotient to low half and remainder to high half"), and in the 8065 one, note 15, PDF 234.
- **Alignment** (SWMAN §4-4, pp. 4-2/4-3, PDF 218-219): "the microprocessors require that all
  operands (non-inclusive to an instruction format) ... must be aligned on an address that is evenly
  divisible by their length in bytes. This is an operational requirement and must be strictly
  adhered to". WORD = even address. DOUBLE-WORD = an address ending in 0, 4, 8 or C. Also SWMAN
  PDF 18 (8061 architecture: "requires that all bytes, words, and double-words must be aligned"),
  HWREF 5-7, p. 5-61 (PDF 117) and HWREF 6-10, p. 6-104 (PDF 236: the 8065 rules are "the same as
  the 8061"). FACT.
- So a **legal DIVB has Rb even** (remainder at Rb+1 ≤ 0xFF), and a **legal DIVW has Rb a multiple
  of 4**, Rb ≤ 0xFC (remainder at Rb+2..Rb+3 ≤ 0xFF). **A legal divide can never spill past 0xFF.**
  A DIVB with Rb = 0xFF, or a DIVW with Rb = 0xFE/0xFF, is a misaligned operand. FACT.
- What a misaligned operand does: **UNKNOWN**. Ford gives no behaviour. Intel says, for MCS-96:
  "WORD operations to odd addresses are not guaranteed to operate in a consistent manner", and
  DOUBLE-WORD dividends "must be aligned at an address that is evenly divisible by four" (C196
  §3.1.4-3.1.7, pp. 3-3/3-4, PDF 58-59); `lreg` and `Dlreg` must be in 00-FCH (C196 Table A-5,
  PDF 445).
- Related: HWREF 6-5.3.7, p. 6-20 (PDF 152): if a reset lands during an 8065 double-word RAM
  write "(e.g., a word divide, normalize, etc.), the second word of the double-word will not be
  stored". So the remainder word is written as a second, separate word write (FACT).

### 2.2 Corpus

Reached code, 196 images:

| CPU | DIV sites (byte / word; signed included) | Misaligned or top-of-file destination |
|---|---|---|
| 8061 (116 images) | 8,161 (1,234 / 6,927) | **0** real. 1 walker false start: LHBL1 `P2Y0.bin` 0x7904 `divw R3a,...` lies inside `ldw R30,#795a` (0x78ff) / `call 7e95` (0x7903) of a coherent linear decode. The walker reached 0x7901 from a candidate, not by flow |
| 8065 (80 images) | 3,160 (493 / 2,667) | **0** |

No DIVB has destination 0xFF, and no DIVW has destination 0xFE, 0xFF or any value that is not a
multiple of 4. MUL, for comparison: 2 hits, neither real. One is RYAL0 `LUF4.BIN 0:e877`
`ml2w Rf6,...`, one byte into `call f1e6` of a call chain at `0:e86d-e881` (INFERENCE: an artefact
of the walker's inline-argument measurement for the call to `0:e106`). The other is the
`0x100_v002` test program `8:254b ml3w R15,...`, a deliberate odd-SFR test.
Raw byte patterns at every offset (data included): 16,721 (8061) and 47,136 (8065) misaligned DIV
encodings. None is a reached instruction start.

### 2.3 Recommended emulator behaviour

No traced code reaches the case, so this is about making the two cores agree, not about matching
silicon. Today the 8061 core writes the remainder to `b + size` as a 16-bit address, which can
spill into 0x0100: on the 8061 that is **external working memory** (HWREF Table 5-13, PDF 117).
The 8065 core wraps the 8-bit register number to 0x00, the zero register, so the write is dropped.
- Make the 8061 core wrap within the 8-bit register address, as the 8065 does. INFERENCE: register
  direct operands are 8-bit addresses that "can only reference memory locations internal to the
  microprocessor IC chip" (SWMAN §4-3, PDF 218), so a register-direct operation cannot reach
  external memory.
- Count misaligned DIV/MUL/double-word operands in a stat, like `signed_prefix_misuse`, so a modified
  ROM that does this is visible. Label the result UNKNOWN in code.

---

## Q3. FE (signed) prefix before SKIP and other opcodes

### 3.1 Documents

- **8061**: HWREF 5-5.3, p. 5-56 (PDF 112): "The 8061 instruction set includes a Signed (SIGND)
  prefix instruction for converting an unsigned divide or multiply into a signed operation. **If the
  sign prefix precedes any other type of instruction it performs no operation upon execution.** The
  sign prefix only affects the instruction that it precedes." Allowed with the prefix: DIVB, DIVW,
  ML2B, ML2W, ML3B, ML3W (Fig 5-27). FACT.
- HWREF 8061 notes, p. 5-64 (PDF 120): "The 8061 can be paused between the signed prefix and the
  ensuing instruction. When this occurs, the prefix is lost". FACT: SIGND is an instruction cycle of
  its own, ahead of the instruction it modifies.
- **Both CPUs**: SWMAN 3-3, p. 3-10 (PDF 52): SIGND is "a single byte instruction (opcode ^FE) ...
  The sign prefix only affects the instruction that it precedes." Fig 3-4 (PDF 53) lists SIGND's
  modifiable instructions as DIVB, DIVW, ML2B, ML2W, ML3B, ML3W. On the 8065 the same FE is ALT
  before CALL, POPP, POPW, PUSHP, PUSHW, RET, RETEI, SCALL (SWMAN 3-4, PDF 53). SWMAN Ch. 11 and
  Appendix A (PDF 455, 461-462) list no "FE + other" behaviour, and FE is not in the
  unassigned/unusable tables. HWREF 6-8.3, p. 6-98 (PDF 230) repeats the 8065 text without the
  8061's "performs no operation" sentence.
- **SKIP** (SWMAN p. 3-159, PDF 201): "(PC) ← (PC)+1; fetch but do not execute next instruction
  byte". "SKP is actually 1 instruction byte long although 2 bytes are fetched". "PREFIXES ALLOWED:
  None". It "can be used to force the microprocessor to ignore one byte instructions only (e.g. ...
  bank prefixes, etc.)". FACT. (`implementation-findings.md` F2: SKIP is 1 byte and resumes at +2.)
- Interrupts and pause are not serviced between SIGND/ALT and its instruction on the 8065 (HWREF
  6-80 table, PDF 212; 6-89, PDF 221). FACT.

**Conclusion.**
- FACT (8061): `FE 00 xx` = SIGND (no effect), then SKIP at FE+1, which steps over `xx`, so
  execution resumes at **FE+3**.
- INFERENCE (8065): the same. The 8065 text keeps the 8061 prefix definition and uses FE as ALT
  only before stack opcodes, and SKIP is not one. Confirm on silicon by running `FE 00 xx yy` with
  xx = a one-byte marker (e.g. `stc`).
- The 8065 core (`pc = next + 1`, with `next` past the whole prefixed instruction) already does
  this.
- The 8061 core (`pc = ins.addr + 2`, `cpu.rs:451`) resumes at FE+2 and **executes the byte the
  SKIP should skip**. For an unprefixed SKIP both formulas agree. The fix is `next + 1`
  (`ins.addr + ins.len + 1`) on the 8061 too.
- An FE before any other non-MUL/DIV opcode should execute the opcode unchanged. Both cores already
  do this apart from SKIP, and they count it in `signed_prefix_misuse`.

### 3.2 Corpus

| CPU | Reached instructions with FE prefix not on MUL/DIV (and not ALT) | Raw byte patterns FE + non-MUL/DIV at any offset | of which `FE 00` |
|---|---|---|---|
| 8061 (116 images) | **0** in every image | 20,996 | 503 (in 95 images) |
| 8065 (80 images) | **0** in every image (31 legitimate ALT forms) | 27,081 | 2,600 (in 78 images) |

17,557 of the raw FE patterns sit inside program bytes, as operand bytes of other instructions
(e.g. `ad3w R3a,Rf4,#fe`). The rest are data. None is a reached instruction start, so the per-image
count of real occurrences is 0 everywhere. A related idiom, FACT from
`02-processors/8065/v2-groundwork/P3M.md` (P3M-05): P3M `8:7E34` branches one byte into an
`sml2w` at `8:7E39` to run the **unsigned** form on the same bytes. HOG0 `0x9248/0x9249` does the
same (`identity.rs` docs). That is FE skipped by a branch, not FE before another opcode.

---

## Q4. 8065 interrupt registers (and HSI) at reset

**Citation check.** `periph65.rs:13` ("Reset leaves pending and mask as they were (HWREF:
'indeterminate' ...)") is supported:
- HWREF 6-5.15.1, p. 6-78 (PDF 210): "Following an 8065 reset, the interrupt pending registers and
  interrupt mask registers are **not cleared and are in an indeterminate state** but interrupt
  service is disabled by the clearing of the 'Interrupt Service Enable' bit in the PSW. Therefore,
  software should initialize ... prior to enabling interrupt service". FACT.
- Table 6-23, p. 6-88 (PDF 220): "All Interrupt Mask Registers: Not Cleared, Must be software
  cleared"; "All Interrupt Pending Registers: Not Cleared, Must be software cleared". PSW = ^6000
  (interrupt service disabled). FACT.

**Power-on vs warm reset.** HWREF 6-7.1, p. 6-87 (PDF 219): the 8065 is reset when the RESET pin is
pulled low externally or the watchdog times out. Both act on the same internal reset line, run the
same 12-state microcode `FF` sequence, and lead to the one Table 6-23. HWREF distinguishes the
causes only for:
- 0x1B b6: watchdog vs external/power-up (6-85, PDF 217);
- the watchdog, which is disabled after power-up, an external reset and a watchdog reset alike
  (6-5.17.1, PDF 217), so there is no difference in practice;
- the general register file: "Following the initial application of both VDD and KAVDD ... data
  within the on-board RAM banks are indeterminate", while RAM access is disabled while RESET is
  held low "so that RAM data will not be disturbed" (6-5.3.8, p. 6-20, PDF 152). So RAM is kept
  across a warm reset and is random only at first power.
- The reset sequence length is CONFLICT C22 (pocket guide: 12 states external, 14 watchdog;
  silicon.md).

**No power-on vs warm distinction is drawn for the interrupt mask, interrupt pending, or HSI
state.** FACT (absence, in 6-5.15.1, Table 6-23 and 6-5.8.9).
- INFERENCE: "Not Cleared" means the reset logic does not touch them. After a warm reset they hold
  their pre-reset contents plus any edges latched since. After first power-up they are arbitrary.
  Settles: on a module, read 0x08/0x09/0x10-0x17 as the first instructions after a forced watchdog
  reset (HWREF 6-5.17.2 gives the method), having set known values before.
- **HSI at any reset** (6-5.8.9, p. 6-31, PDF 163; Table 6-23, PDF 220):
  - the FIFO is cleared/empty and the transition mask (0x0C) is cleared (all inputs masked);
  - IOS b1 and b2 are cleared;
  - the holding-register status is "Empty", but the contents of 0x0D/0x0E-0x0F and of the
    edge/mode register 0x1A are indeterminate;
  - "bits 4 (Input Data Available) and 7 (FIFO 50% Full) may be set in the I/O interrupt pending
    register and must be cleared after a reset". FACT.
  - The FIFO stays empty until software unmasks inputs (FACT, same paragraph).

**Recommended.**
- Warm reset (RESET pin, watchdog): keep the mask and pending as they are. The current behaviour
  matches the INFERENCE above.
- Power-on: any value is faithful. Use a fixed value (0) and label it a choice, not a fact.
  Production images initialise these registers (`periph65.rs` note).
- HSI on every reset: empty the FIFO, clear the mask and IOS b1/b2, leave edge/mode and the holding
  contents as they were. Optionally the pending bits HWREF names may be set; UNKNOWN whether they
  ever are. Keep that off by default.

---

## Q5. 8065 word registers 0x18 (HSO state) and 0x1C (time/count read)

### 5.1 Documents

- **Table 6-5**, p. 6-15 (PDF 147, read from the page image):

  | Address | Read access, register | Write access, register |
  |---|---|---|
  | 0018 | E, HSO State Register Low Byte | E, "Note" |
  | 0019 | W, HSO State Register High Byte | W, "Note" |
  | 0019 | B, Low Speed Serial Input Byte C | B, Low Speed Serial Output Byte C |
  | 001C | E, HSO Time/Count Read Register Low Byte | E, "Note" |
  | 001D | W, HSO Time/Count Read Register High Byte | W, "Note" |
  | 001D | B, Low Speed Serial Input Byte D | B, Low Speed Serial Output Byte D |

  Legend: "NOTE: This address location is read-only. Data written to this location is not
  stored." Access codes: B = byte, W = word, E = either. FACT.
- HWREF 6-14 (PDF 146): "The 8065 does not use the least significant address bit from a word
  reference to access an SFR in a word location." So a word reference to 0x19 or 0x1D is the same as
  to 0x18 or 0x1C. FACT.
- **0x18**, 6-5.9.1.5 and Fig 6-15, p. 6-40 (PDF 172, image): "The 16-bit HSO state register (^0018
  and ^0019) enables software to determine at any time the state of the port outputs HSO0 thru HSOF
  (not actual pin state). Data written to this register will not be stored nor affect the HSOs state.
  Following an 8065 reset, this register is cleared." The figure marks it "WORD READ ONLY,
  INDIRECTLY WRITTEN VIA CAM", with 0x19 b7 = HSOF ... 0x18 b0 = HSO0. Table 6-23: HSO State
  Register ^0000. FACT.
- **0x1C**, 6-5.9.1.6, p. 6-40 (PDF 172): "Data can only be loaded into this register from the CAM
  in the CAM manual-load mode ... Whenever this register is full of data, it sets bit 5 in the I/O
  status ... This register can be read only using a word reference. Any data written to the
  register's location is not stored. Following an 8065 reset, this register is cleared." 6-43
  (PDF 175): "Old data remains in the time/count read register until another time-slot is read in
  the manual-load mode." Table 6-23: Time/Count Read Register "Empty". FACT.
- `io-timing.md` §8065 rows (line 214) and `silicon.md` line 158 agree ("time/count read
  0x001C-0x001D (word read), output state 0x0018-0x0019 (word read; written only through the CAM)").

**What a word write does: nothing is stored** in either register (FACT). What a word write does to
the byte-only LSO registers that share the odd address (0x19 = LSO byte C, 0x1D = LSO byte D):
Table 6-5 gives the W row at 0x0019/0x001D as "Note" and the LSO only on the **B** row. So a word
write to 0x18/0x1C does **not** write LSO C/D (INFERENCE from the table layout; no ROM writes these
words). Byte reads: 0x18 = HSO0-7 (E, FACT). 0x1C byte read: Table 6-5 says E (low byte) but
6-5.9.1.6 says word only, so it is UNKNOWN. A byte write to 0x18/0x1C is not stored (FACT,
"Note"). The "LDB to a word SFR sign-extends" rule (6-14) applies to writable word SFRs, so there
is nothing to store here.

**What 0x1C reads.** 0x0000 from reset until a manual-load slot read loads it. After that it holds
the last value read until another manual-load read (FACT). The silicon logs (VILE 128 samples, P3M
1,408 samples; `io-timing/runs/sfr100-xls-columns.txt`) read 0x0000 every time. The test program
**first writes 0** (`0x100_v002 8:23a1 ldw R1c,R0`) and then word-reads it (`8:23da stw
R1c,[R0+41c]`), so the logs fit "not stored, still clear" and cannot tell it apart from "stored 0".
They confirm the reset/idle value, not the write rule. Whether the read clears IOS b5 is the open
C24.

### 5.2 Corpus

- No production image writes 0x18 or 0x1C (word or byte), and none reads 0x1C. The only accesses
  are the test program's (`8:2372 ldw R18,R0`, `8:2395 stw R18,...`, `8:23a1`, `8:23da`). This
  agrees with `io-timing/runs/scan-8065-c24-c4-c3.txt`.
- 0x18 is read heavily: 472 bit tests, 75 byte reads, **64 word reads**. The word reads decide the
  high-byte question. CVAF1 Drosos_Stock `0:4aa9-0:4ac9`:

  ```
  ldw R4c,R18 ; ldw R4e,R10 ; jnb B1,R4d,.. ; jb B1,R4f,.. ; ldzbw R5a,9 ; scall 4999
  ldw R4c,R18 ; ldw R4e,R10 ; jnb B0,R4d,.. ; jb B0,R4f,.. ; ldzbw R5a,8 ; scall 4999
  jnb B7,R18,.. ; jb B7,R10,.. ; ldzbw R5a,7 ; ...
  ```

  R10 is HSO interrupt pending #1 (codes 0x00-0x0F). Bit n of 0x18's word is tested against pending
  bit n and passed as channel number n, for n = 9, 8, 7, 6 ... So word bit 9 is HSO9, which makes
  the **high byte HSO8-15** (FACT: ROM code consistent with Fig 6-15; INFERENCE on the routine's
  purpose, a "pin on without its pending interrupt" check). The same reached `ldw R4c,R18; ldw
  R4e,R10` pair is in CRAJ0, CVAE7, JCOL, KMAK6, MPAL6, PYAF2, RVAF3, RVAFB, RYAF0, RYAK1, RYAL0,
  RZASA and RZAU1 as well (14 strategy folders with CVAF1). The bit-9/channel-9 pairing was also
  read in full in KMAK6 `0:46bd-46d1` and RZASA MPON `0:5ecc-5ee0`.

### 5.3 Recommended emulator behaviour

- **Word read 0x18/0x19**: return all 16 HSO state bits (`hso_pins` for HSO0-HSOF).
  `bus65.rs` `sfr65_read16` currently returns `peek8(0x18) | peek8(0x19) << 8`, which puts **LSI
  byte C** in bits 8-15. That is wrong under HWREF, and it feeds the wrong value into these
  strategies' HSO8/HSO9 checks. Byte read 0x18 = HSO0-7; byte read 0x19 = LSI byte C (unchanged).
- **Writes to 0x18** (byte or word): store nothing, and do not write LSO C on a word write.
  Today a byte write sign-extends into `mem[0x18..0x19]` and a word write stores both bytes. Nothing
  reads them back, but it should go.
- **0x1C/0x1D**: model the time/count read register: cleared at reset, loaded only by a manual-load
  slot read, held until the next one. A word read returns it. A byte read of 0x1C returns its low
  byte (UNKNOWN, Table 6-5 "E"). A byte read of 0x1D = LSI D. Writes to 0x1C (byte) and word writes
  to 0x1C/0x1D: not stored, and LSO D not written (INFERENCE). Byte write 0x1D = LSO D.
  **Today** a byte write to 0x1C stores and reads back (`peek8` falls to `mem[0x1C]`), and a word
  write to 0x1C stores both bytes, which a word read returns. That contradicts "not stored" (FACT).
  With no manual-load read modelled, 0x1C should read 0x0000 always, which is what both modules
  show.

---

## Still UNKNOWN after this pass

- 0x1B b5 in auto-load mode, and for slots #30/#31. Whether a manual-load **clear** with R = 1
  reserves the slot. What reads MPAL6's saved copy at RAM 0x2E4.
- What silicon does with a misaligned DIV/DIVW/MUL destination (and register-address wrap at 0xFF).
- 8065 FE before SKIP: INFERENCE only (8061 is FACT).
- Interrupt mask/pending after a warm reset (INFERENCE: kept); whether HSI pending bits 4/7 really
  appear after reset.
- Byte read of 0x1C. Whether a word write to 0x18/0x1C leaves LSO C/D untouched (INFERENCE).
  IOS b5 after a 0x1C read (C24).

---

## Appendix: scanner source

Built as a stand-alone crate (`[workspace]` of its own, `eec-emu = { path = "<repo>/emulator" }`,
its own `CARGO_TARGET_DIR`). Run as `auditscan <image>...` over
`find research/09-calibrations -iname '*.bin'`. Set `SHOW=lo-hi` to list reached starts in a range.

<details><summary>src/main.rs</summary>

```rust
//! Audit scan (2026-11-30): walks every image with the emulator's code walker and reports
//! DIV/MUL destinations, FE-prefix misuse, and 8065 SFR 0x18/0x1B/0x1C references.
use eec_emu::decode::{AOp, AluOp, Kind, Size};
use eec_emu::identity::code_map;
use eec_emu::identity65;
use eec_emu::{decode, Bus, CpuKind, Instr};
use std::collections::{BTreeMap, HashSet};

fn a_reg(a: &AOp) -> Option<u8> {
    if let AOp::Direct(r) = a { Some(*r) } else { None }
}

/// Register-file addresses an instruction names directly, with a role.
fn refs(ins: &Instr) -> Vec<(u8, &'static str)> {
    let mut v = vec![];
    match ins.kind {
        Kind::Alu3 { a, b, d, .. } => {
            if let Some(r) = a_reg(&a) { v.push((r, "readA")) }
            v.push((b, "readB")); v.push((d, "write"));
        }
        Kind::Alu2 { op, a, b, .. } => {
            if let Some(r) = a_reg(&a) { v.push((r, "readA")) }
            v.push((b, if op == AluOp::Cmp { "readB" } else { "rmw" }));
        }
        Kind::Ld { a, b, .. } => { if let Some(r) = a_reg(&a) { v.push((r, "readA")) } v.push((b, "write")); }
        Kind::St { a, b, .. } => { if let Some(r) = a_reg(&a) { v.push((r, "write")) } v.push((b, "readB")); }
        Kind::JBit { reg, .. } => v.push((reg, "jbit")),
        Kind::Unary { reg, op, .. } => v.push((reg, if matches!(op, eec_emu::decode::UnOp::Clr) { "write" } else { "rmw" })),
        Kind::Shift { reg, .. } => v.push((reg, "rmw")),
        Kind::Push { a } => { if let Some(r) = a_reg(&a) { v.push((r, "readA")) } }
        Kind::Pop { a } => { if let Some(r) = a_reg(&a) { v.push((r, "write")) } }
        Kind::Djnz { reg, .. } => v.push((reg, "rmw")),
        Kind::Norm { reg, count_reg } => { v.push((reg, "rmw")); v.push((count_reg, "write")); }
        _ => {}
    }
    v
}

fn size_of(ins: &Instr) -> Option<Size> {
    match ins.kind {
        Kind::Alu3 { size, .. } | Kind::Alu2 { size, .. } | Kind::St { size, .. } | Kind::Unary { size, .. } | Kind::Shift { size, .. } => Some(size),
        _ => None,
    }
}

fn main() {
    let files: Vec<String> = std::env::args().skip(1).collect();
    let mut seen = HashSet::new();
    let mut tot: BTreeMap<String, usize> = BTreeMap::new();
    for f in files {
        let bytes = match std::fs::read(&f) { Ok(b) => b, Err(_) => continue };
        let h = eec_emu::sha256::digest(&bytes);
        if !seen.insert(h) { println!("## {f}: duplicate content, skipped"); continue; }
        let mut bus = Bus::new();
        if let Err(e) = bus.load_rom(&bytes) { println!("## {f}: load error {e}"); continue; }
        let kind = bus.kind();
        let map = code_map(&bus);
        let mut list: Vec<(u8, u16, Instr, Vec<u8>)> = vec![];
        if let Some(w) = &map.banked {
            for (&(b, a), _) in &w.starts {
                let ins = identity65::instr(&bus, b, a);
                let by: Vec<u8> = identity65::bytes(&bus, b, a, ins.len as u16).collect();
                list.push((b, a, ins, by));
            }
        } else {
            for a in map.starts() {
                let ins = decode(a, |x| bus.peek8(x));
                let by: Vec<u8> = (0..ins.len as u16).map(|i| bus.peek8(a.wrapping_add(i))).collect();
                list.push((0xFF, a, ins, by));
            }
        }
        if let Ok(rg) = std::env::var("SHOW") {
            let (lo, hi) = rg.split_once('-').unwrap();
            let (lo, hi) = (u16::from_str_radix(lo, 16).unwrap(), u16::from_str_radix(hi, 16).unwrap());
            for (b, a, ins, _) in &list { if *a >= lo && *a <= hi { println!("   start {b:x}:{a:04x} {ins}"); } }
        }
        let k = if kind == CpuKind::I8065 { "8065" } else { "8061" };
        println!("## {f}  cpu={k} reached={}", list.len());
        *tot.entry(format!("images_{k}")).or_default() += 1;
        let loc = |b: u8, a: u16| if b == 0xFF { format!("{a:04x}") } else { format!("{b:x}:{a:04x}") };
        let hex = |v: &Vec<u8>| v.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(",");
        let mut n_div = 0; let mut n_mul = 0;
        for (i, (b, a, ins, by)) in list.iter().enumerate() {
            let (is_div, is_mul, dest, size) = match ins.kind {
                Kind::Alu2 { op: AluOp::Div, size, b: d, .. } => (true, false, d, size),
                Kind::Alu2 { op: AluOp::Mul, size, b: d, .. } => (false, true, d, size),
                Kind::Alu3 { op: AluOp::Mul, size, d, .. } => (false, true, d, size),
                _ => (false, false, 0, Size::Byte),
            };
            if is_div || is_mul {
                if is_div { n_div += 1 } else { n_mul += 1 }
                let align = if size == Size::Byte { 2 } else { 4 };
                let tag = if is_div { "DIV" } else { "MUL" };
                *tot.entry(format!("{k}_{tag}_{:?}{}", size, if ins.signed { "_signed" } else { "" })).or_default() += 1;
                if dest % align != 0 || dest as u16 + 2 * size.bytes() > 0x100 {
                    *tot.entry(format!("{k}_{tag}_misaligned_or_top")).or_default() += 1;
                    println!("  {tag}-MISALIGN {} {:<20} {}  (dest 0x{:02x}, {:?})", loc(*b, *a), hex(by), ins, dest, size);
                }
            }
            if ins.signed && !matches!(ins.kind, Kind::Alu2 { op: AluOp::Mul | AluOp::Div, .. } | Kind::Alu3 { op: AluOp::Mul, .. }) {
                let fe_at = by.iter().position(|&x| x == 0xFE).unwrap_or(0);
                let op = by.get(fe_at + 1).copied().unwrap_or(0);
                *tot.entry(format!("{k}_FE_misuse")).or_default() += 1;
                *tot.entry(format!("{k}_FE_misuse_op{op:02x}")).or_default() += 1;
                println!("  FE-MISUSE {} {:<20} {}", loc(*b, *a), hex(by), ins);
                for j in i.saturating_sub(2)..(i + 3).min(list.len()) {
                    let (b2, a2, i2, by2) = &list[j];
                    println!("      {} {:<20} {}", loc(*b2, *a2), hex(by2), i2);
                }
            }
            if ins.alt { *tot.entry(format!("{k}_ALT")).or_default() += 1; }
            if kind == CpuKind::I8065 {
                for (r, role) in refs(ins) {
                    let sz = size_of(ins);
                    let word = matches!(sz, Some(Size::Word) | Some(Size::Dword)) || matches!(ins.kind, Kind::Ld { kind: eec_emu::decode::LdKind::Ldw, .. } | Kind::Push{..} | Kind::Pop{..});
                    let hit = match r { 0x1B => true, 0x18 | 0x1C => true, 0x19 | 0x1D => !word, _ => false };
                    if !hit { continue }
                    let key = format!("8065_sfr{r:02x}_{role}_{}", if word { "word" } else { "byte" });
                    *tot.entry(key.clone()).or_default() += 1;
                    println!("  SFR {key} {} {:<20} {}", loc(*b, *a), hex(by), ins);
                    if r == 0x1B && (role == "readA" || role == "readB") {
                        for j in i + 1..(i + 6).min(list.len()) {
                            let (b2, a2, i2, by2) = &list[j];
                            println!("      {} {:<20} {}", loc(*b2, *a2), hex(by2), i2);
                        }
                    }
                }
            }
        }
        println!("  totals: div={n_div} mul={n_mul}");
        // Raw: every byte offset, reached or not.
        let banks: Vec<u8> = match &map.banked { Some(w) => w.banks.clone(), None => vec![0xFF] };
        let (mut fe_raw, mut fe00_raw, mut div_bad_raw) = (0usize, 0usize, 0usize);
        for bk in banks {
            let rd = |x: u16| if bk == 0xFF { bus.peek8(x) } else { identity65::bytes(&bus, bk, x, 1).next().unwrap() };
            for off in 0x2000u32..0xFFF8 {
                let off = off as u16;
                let b0 = rd(off);
                let prog = match &map.banked { Some(w) => w.is_program(bk, off), None => map.is_program(off) };
                if b0 == 0xFE {
                    let ins = if bk == 0xFF { decode(off, |x| rd(x)) } else { eec_emu::decode_8065(off, |x| rd(x)) };
                    if ins.signed && !matches!(ins.kind, Kind::Alu2 { op: AluOp::Mul | AluOp::Div, .. } | Kind::Alu3 { op: AluOp::Mul, .. }) {
                        fe_raw += 1;
                        if prog { println!("  RAW-FE-IN-PROGRAM {} {}", loc(bk, off), ins); }
                        if rd(off.wrapping_add(1)) == 0x00 { fe00_raw += 1; }
                    }
                }
                if matches!(b0, 0x8C..=0x8F | 0x9C..=0x9F) {
                    let ins = if bk == 0xFF { decode(off, |x| rd(x)) } else { eec_emu::decode_8065(off, |x| rd(x)) };
                    if let Kind::Alu2 { op: AluOp::Div, size, b: d, .. } = ins.kind {
                        let align = if size == Size::Byte { 2 } else { 4 };
                        if d % align != 0 { div_bad_raw += 1; }
                    }
                }
            }
        }
        println!("  raw: fe_misuse={fe_raw} fe00={fe00_raw} div_misaligned={div_bad_raw}");
        *tot.entry(format!("{k}_raw_fe_misuse")).or_default() += fe_raw;
        *tot.entry(format!("{k}_raw_fe00")).or_default() += fe00_raw;
        *tot.entry(format!("{k}_raw_div_misaligned")).or_default() += div_bad_raw;
    }
    println!("#### TOTALS");
    for (k, v) in &tot { println!("{k}\t{v}"); }
}
```

</details>
