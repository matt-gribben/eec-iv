> **Archived input to [`../../io-timing.md`](../../io-timing.md).** Research report on the emulator I/O model audit against the documents, with constant-mutation test runs, written 2026-11-21 against main `3ac0a0a`. The reference page is the reconciled position: where this report and `io-timing.md` differ, `io-timing.md` the Reconciliation section (§11) says which statement holds and why. Paths: `<repo>` is the repository root; `<work>` and `<scratch>` were the research working directories, and files under them other than the run logs and tools copied to [`../runs/`](../runs/) and [`../tools/`](../tools/) were not kept (page renders, `pdftotext` extracts, listing caches); [`../tools/scripts/pg.sh`](../tools/scripts/pg.sh) and `page.sh` regenerate the page lookups from a `pdftotext -layout` extract. Branch `hw-boards`, cited below as `git show hw-boards:...`, was merged into main as `a7afb11` and deleted; its files are now at `research/05-hardware-io/boards/` on main.

# Emulator I/O model against the hardware documents

**Status.** Audit of `emulator/` at main 3ac0a0a, 2026-11-21. Research only; no repository file was changed.
- Line numbers are those of 3ac0a0a.
- Main moved to ce48d12 during the work. Of the audited files, only `periph.rs` changed, adding an HSI edge ring for display (no timing change; `git diff 3ac0a0a ce48d12 -- emulator/src`). Its line numbers shift by up to about 25.

**Scope.**
- Emulator files: `emulator/src/periph.rs`, `bus.rs`, `cart.rs`, `cpu.rs` (interrupt entry and exit), `cpu65.rs`, `bus65.rs`.
- Each constant and each behaviour is set against the Ford documents and against ROM code where the ROM decides it.
- Each row says whether the emulator matches, differs (with the effect on timing a strategy would see), or does not model the item.

**Labels.**
- **FACT**: stated by a primary document, read from ROM code, or seen in a saved run.
- **INFERENCE**: reasoned from facts.
- **CONFLICT**: two primary statements disagree.
- **UNKNOWN**: no document or ROM settles it; the entry says what would.

**Units.**
- One machine state = 3 / f_xtal, and one master I/O timer count = 12 states (HWREF Table 5-4, PDF 75).
- | Crystal | State | Timer count |
  |---|---|---|
  | 12 MHz | 250 ns | 3.0 µs |
  | 15 MHz | 200 ns | 2.4 µs |
  | 18 MHz | 166.7 ns | 2.0 µs |
- Effects are given in states first, then in µs at 12 / 15 / 18 MHz where that helps.

**Source keys.** Page numbers are Ford's printed page, then the PDF page of the local file.
- **HWREF**: `research/10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf`. The text extract used is `<scratch>/hwref.txt`, one form feed per PDF page.
- **SM**: `EEC-IV_Software_Manual.pdf`, extract `<scratch>/swman.txt`.
- **Cloud**: `eectch98.pdf`, extract `<work>/eectch98.txt`.
- **A9L LST**: `emulator/testdata/A9L_lst.txt`. Lines are quoted by ROM address.
- **rom-demand**: `git show hw-boards:research/05-hardware-io/boards/eec-iv/rom-demand.md` (commit e0bf6af) and its `data/` files.
- **Mutation runs**: `../runs/mutation/*.log` (section 9).

---

## 0. Summary

1. **On-chip timing is counted in machine states, so it does not depend on the crystal.** The emulator copies that structure exactly, so the code-to-timer relationship is the same for a 12, 15 or 18 MHz image.
   - The crystal enters only where a state count is turned into seconds, or seconds into states. `STATES_PER_SECOND` = 5,000,000 is fixed at 15 MHz for every image.
   - For a 12 MHz image, every time crossing that boundary is off by 15/12 = 1.25. For an 18 MHz image it is off by 15/18 = 0.833. Section 7 has the factor per consumer.
2. **8061 constants that match the documents (FACT):**
   - timer prescale 12;
   - HSO CAM depth 12;
   - HSI FIFO 11 slots plus a holding buffer;
   - A/D 176 states;
   - watchdog maximum 49,152 states;
   - all eight I/O-status bit positions and the reset value 0xC8;
   - interrupt vectors and priorities;
   - the 21-state interrupt entry, with an internal stack only.
3. **8061 behaviours that differ (largest first):**
   1. **Instruction timing charges one count per form, close to SM's internal-operand column.** SM gives a second, larger count for external operands and an external stack (for example LDW indirect 6/11, PUSHW long-indexed 12/16 and 16/20, POPP 9/12, RETI 12/16, interrupt entry 21/23).
      - Every A9L table lookup, every access to RAM at 0x100 and above, and every push to A9L's stack at 0x048C runs 4 to 5 states fast in the emulator.
      - So code runs faster than the timer than it does on silicon. This is the largest timing difference found, but it is CPU timing, not port timing (§5).
   2. **HSO edges are one timer count early.**
      - Silicon changes the pin up to one count after the compare (HWREF 5-28/5-29), and A9L writes `time − 1` to compensate (LST 0x241B).
      - The emulator changes the pin at the compare.
      - So every A9L HSO edge comes 0 to 12 states early (up to 2.4 µs at 15 MHz). Pulse widths are unchanged (§2.4).
   3. **Interrupt sampling is about one instruction off.** SM 3-170 has the CPU sample at the start of an instruction and act at the start of the next.
      - The emulator samples at the end of the instruction. An event that arrives during an instruction is serviced one instruction earlier than on silicon (INFERENCE).
      - EI is the other way round: by the 8061/8065 contrast in SM 3-67 the interrupt follows the 1st instruction after EI, and the emulator waits for the 2nd (INFERENCE, strong). §4.
   4. **The HSI data-available interrupt and I/O status b2 appear at once.** Silicon needs 42 to 58 states from the edge (HWREF 5-25).
      - The emulator adds a fixed +2-count time tag, where silicon gives +1 or +2.
      - The 16-state capture limit and the 2-16 state sample-register delay are not modelled (§2.3).
   5. **The watchdog always expires at the maximum.** It fires 49,152 states after the last write. Silicon fires 46,080 to 49,152 states after it, depending on the phase of timer bit 7 (§2.6).
   6. **Smaller items:**
      - the I/O status b0 pulse after every HSO write;
      - BIDI's 12-state latency;
      - the A/D b3 clearing 2 states late;
      - a word read of 0x04 returning 0xFF in the high byte;
      - no lost interrupts on a read-modify-write of 0x09;
      - zero-width HSO pulses when one count holds opposite commands for the same channel;
      - LSO log stamps taken at instruction start.
4. **The 8065 path runs the 8061 peripheral model.** That gives:
   - a timer counting every 12 states (silicon: 32);
   - a 16-bit timer (silicon: 24-bit);
   - a 12-slot CAM (silicon: 30 usable slots);
   - an 11-slot FIFO (silicon: 15);
   - A/D in 176 states (silicon: 174);
   - no interrupts at all.

   The 8065 watchdog in `bus65.rs` matches HWREF. Everything else timed on an 8065 image runs 32/12 = 2.67 times fast against its instructions (§6).
5. **Things the documents or ROMs settle that the source comments call UNKNOWN or INFERENCE:**
   - The HSI FIFO is 11 slots plus a separate holding buffer, 12 events in all (FACT, HWREF 5-22 and 5-25).
   - I/O status b1 counts FIFO slots only (FACT, HWREF Table 5-8).
   - An odd-address word access to external memory reads its bytes in reverse order (FACT, SM 5-34).
   - The CART INT pulse is a valid edge for the 8061 external interrupt at any crystal from 12 to 18 MHz (FACT, HWREF 16-16 and 5-37).
   - The 8061's RETI does not set PSW.I (FACT, SM 3-123 and PDF 26). Vectoring does not clear it either (INFERENCE, strong, from SM 5-11). HWREF Table 5-3 says otherwise on both counts, and SM wins (§4.1).

   Still open:
   - HSI0/HSI1 edge polarity: CONFLICT, not decided by A9L.
   - HSO channels A-E without bit 5: CONFLICT, A9L never uses it.
   - Whether a read of 0x05 services the 8061 watchdog: CONFLICT, A9L writes it.

---

## 1. Constants

| Constant (file:line) | Emulator | Document | Verdict |
|---|---|---|---|
| `TIMER_PRESCALE` (periph.rs:36) | 12 states per count | HWREF 5-3.6 (5-21, PDF 77): "clocked once every twelve machine states ... 36 divided by the 8061's crystal frequency"; Table 5-4 note 2 (PDF 75) | **Match (FACT)** for the 8061. Wrong for the 8065 (32; §6) |
| `STATES_PER_SECOND` (periph.rs:42) | 5,000,000 (15 MHz) | Table 5-4 note 1: state = 3 / f_xtal. Images are built for 12, 15 or 18 MHz (rom-demand §1, FACT from ROM K tables and 1 ms tick constants) | **Correct for 15 MHz images only.** Fixed for every image. §7 |
| `HSO_CAM_DEPTH` (periph.rs:48) | 12 | HWREF 5-26 (PDF 82): "can hold up to twelve timed output events"; 5-27 (PDF 83): "12 x 24-bit word output command stack"; 5-28: "It takes twelve 24-bit words to fill the stack" | **Match (FACT)** |
| `HSI_FIFO_DEPTH` (periph.rs:46) | 11 FIFO slots + 1 holding register | HWREF 5-22 (PDF 78): "an 11x24-bit FIFO stack, and a 24-bit input holding buffer". 5-25 (PDF 81): "2 machine states for data to transfer from one 24-bit word slot to the next ... 2 machine states ... to the HSI input holding registers. Thus, it can take up to 24 machine states" (11 × 2 + 2 = 24, i.e. 11 slots then the registers) | **Match (FACT).** The comment's "11 or 12 is UNKNOWN" is settled: 11 slots plus the separate holding buffer, so 12 events in all before loss. `periph.rs` test `hsi_fifo_order_pop_on_data_read_and_overflow` already pins 12 |
| `AD_STATES` (periph.rs:40) | 176 | HWREF 5-3.10 (5-33, PDF 89) and 5-35 (PDF 91): "each 8061 A/D conversion takes 176 machine states"; Table 5-4 note 6 | **Match (FACT)** for the 8061. The 8065 is 174 (HWREF Table 6-8 note 6, 6-25, PDF 157) |
| `WATCHDOG_STATES` (periph.rs:38) | expiry when more than 49,152 states pass after a write to 0x05 | HWREF 5-43/5-44 (PDF 99-100), SM 5-7 (PDF 239): a 4-bit counter "clocked by the eighth stage of the master I/O timer", expiring on F→0; Tw(min) = 138,240 / f_xtal = 46,080 states; max 49,152 (Table 5-4 notes 4-5) | **Max only.** §2.6 |
| `IOS_HSO_FULL` 0x01 | b0 | HWREF Fig 5-22 / Table 5-8 (5-42/5-43, PDF 98-99) | **Match (FACT)**; its timing differs, §2.4 |
| `IOS_HSI_OVF` 0x02, threshold ≥ 8 FIFO items (periph.rs:382) | b1 | Table 5-8: "If there are eight or more data items in the stack ... cleared when the stack contains seven or less"; 5-24: "three or less empty locations" (11 − 3 = 8) | **Match (FACT).** The comment's INFERENCE that the holding register is not counted is FACT: Table 5-8 counts "the stack" |
| `IOS_HSI_READY` 0x04 | b2 | Table 5-8 | **Match (FACT)**; timing §2.3 |
| `IOS_AD_READY` 0x08 | b3; set at reset | Table 5-8, Table 5-9 (PDF 102) | **Match (FACT)**; clears 2 states late on silicon, §2.5 |
| `IOS_IN_SERVICE` 0x10, `IOS_LEVEL_HIGH` 0x20 | b4, b5 | Fig 5-22, Table 5-8; HWREF 5-41 (PDF 97) | **Match (FACT)** for reads. Writes differ, §2.7 |
| `IOS_ALWAYS_ONE` 0xC0 | b6-b7 read 1 | Fig 5-22: "Bits 6 and 7 are not used and are always read as 'one's'" | **Match (FACT)** |
| I/O status reset value | 0xC8 | Table 5-9 (PDF 102): 11001000 | **Match (FACT)** |
| `irq` bit numbers and `is_high` (periph.rs:18-31) | bits 0-7 → 0x2010-0x201E; bits 5-7 high | HWREF Table 5-7 (5-39, PDF 95), SM Table 5-6 | **Match (FACT)** |
| Interrupt entry cost (cpu.rs:663) | 21 states | Ford pocket guide C10, as quoted in `research/03-instruction-set/interrupt-vector.md` §2.3 (the page image was not re-read here): "21 (internal stack) / 23 (external stack)" | **Internal stack only.** §4.3 |
| HSI time tag (periph.rs:527) | +2 counts | HWREF 5-24 (PDF 80): "may be 1 or 2 counts greater"; Fig 5-12 worst case n+2 | **Worst case only.** §2.3 |
| `WATCHDOG_TICK_STATES` 32 × 256, `WATCHDOG_COUNT` 16 (bus65.rs:82, 88) | 8065 | HWREF Table 6-8 (PDF 157): count = 96 / f_xtal = 32 states; watchdog 122,880 min / 131,072 max | **Match (FACT).** 15 × 8,192 = 122,880 and 16 × 8,192 = 131,072 |
| CART `XTAL_HZ` 4,915,200 (cart.rs:54) | own crystal | HWREF Table 16-1, §16-3.2.3 | **Match (FACT).** Converted to CPU states through the fixed 5 M (§7) |

---

## 2. 8061 port behaviours

### 2.1 Master I/O timer
- **Increment, wrap and overflow interrupt.**
  - Emulator: +1 every 12 states (`tick`, periph.rs:650-659). On wrap from 0xFFFF it sets pending bit 1, and it reads 0 after reset.
  - Document: HWREF 5-21 (PDF 77): "When the count ... rolls-over ... it generates an interrupt by setting bit 1"; "cleared to 0000 following an 8061 reset".
  - **Match (FACT).**
- **Writes to 0x06/0x07.** Ignored by the emulator. HWREF 5-21: "cannot be written, and writing ... will not affect its operation". **Match (FACT).**
- **Byte reads of 0x06/0x07.**
  - The emulator returns each byte of the live timer.
  - HWREF Fig 5-9: "The master I/O timer is word-read only". What a byte read returns on silicon is not stated.
  - A9L reads it as a word (`ldw R8c,R6` @2748, `sb3w R84,R6,R8c` @23c4; LST).
  - **UNKNOWN** for byte reads. No effect on A9L (FACT, LST).
  - Settled by: a strategy that byte-reads 0x06/0x07 and depends on the value, or a silicon read.
- **When a read sees the timer.**
  - The emulator executes the whole instruction at its start state, then advances the peripherals by the instruction's states (cpu.rs:643-644), so a read of 0x06 sees the timer as it was when the instruction began.
  - On silicon the operand is read in a later state of the instruction (SM 3-170 describes operand transfer in the last states).
  - **Difference (INFERENCE):** a timer read can be one count stale when a count boundary falls inside the instruction. That is up to 1 count: 3.0 / 2.4 / 2.0 µs.

### 2.2 Interrupt pending and mask registers (0x08, 0x09)
- **Pending bits and vectoring.**
  - Emulator: pending bits set when the event happens, cleared on vectoring, with priority by bit number. A software write to 0x09 replaces it.
  - Document: HWREF 5-39 (PDF 95): set on the event, "remains set ... until the 8061 vectors ... or until the bit is cleared by software". **Match (FACT).**
- **Interrupts lost during a read-modify-write of 0x09.**
  - HWREF 5-39 and SM 5-34 (PDF 266): an AND/OR/XOR/LD/ST on 0x09 reads it, operates, and writes back. "Any interrupt(s) occurring during these operations may be lost".
  - The emulator applies the instruction's write before advancing the peripherals, so an event inside the instruction is set after the write and is never lost.
  - **Not modelled (FACT, code).** The emulator is more lenient. A9L touches 0x09 only during initialisation (@20fe per the `periph.rs` comment).
- **Accessing 0x08 with interrupts enabled.**
  - HWREF 5-38/5-39 and SM 5-34: this "will produce a hardware anomaly during execution of the first return (RET or RETI) instruction". The cure is DI then NOP, or a DI two instructions ahead.
  - **Not modelled.** A9L's timer-overflow ISR (0x273D, a low-level ISR) writes the mask with `di` @274b directly before `ldb R8,a1` @274c. That is neither of Ford's two sequences, and a high-level interrupt (HSI0, HSI1, HSO1) can nest in that ISR (§4.1). On pre-step-D silicon an HSI0/HSI1 rising edge in that window would trigger the anomaly; the emulator cannot show it.
- **Reset.**
  - The emulator keeps mask and pending across a reset and starts both at 0 on power-on.
  - Table 5-9 (PDF 102) says "Not Cleared". HWREF 5-41 says "set to indeterminate states".
  - **Match (FACT)**: A9L clears both itself (@20f0, @20fe; `periph.rs` comment).

### 2.3 HSI port
| Item | Emulator | Document | Verdict and effect |
|---|---|---|---|
| Capture on an edge of any unmasked pin, all 8 pins plus a time tag | yes (periph.rs:525-536) | HWREF 5-24 (PDF 80) | **Match (FACT)** |
| Sample register 0x0B follows all pins whatever the mask | yes, at once | HWREF 5-23 (PDF 79). 5-25: "latency ... for data in the input sample register to reflect HSI signal states ... is 2 and 16 machine states" | **Difference:** the emulator has no 2-16 state delay. A JB on 0x0B within 16 states of an edge can read the new level where silicon reads the old one (INFERENCE). That is 0.5-4.0 / 0.4-3.2 / 0.33-2.67 µs at 12 / 15 / 18 MHz |
| Time tag | edge's timer value + 2 | HWREF 5-24: "may be 1 or 2 counts greater than the actual time"; Fig 5-12 (worst case) n+2 | **Difference.** Silicon is +1 or +2 depending on phase, so period measurements jitter by ±1 count; the emulator's are exact. A9L subtracts exactly 2 (`ad2w R84,2 ; add propagation delay` @2548, Read_hsi; LST), so its event times are exact in the emulator and 0 to 1 count early on silicon (tag +1 minus 2), i.e. 0 to 3.0 / 2.4 / 2.0 µs (FACT code and HWREF) |
| Minimum input pulse 2 states; maximum capture rate one event per 16 states | not modelled; every edge is a capture | HWREF 5-24 (PDF 80) | **Not modelled.** Two edges less than 16 states apart (on any enabled pins) make two FIFO entries in the emulator. On silicon the second waits for or is merged into the next capture slot (INFERENCE; HWREF does not say which). The A9L plant's edges are milliseconds apart, so no A9L effect (INFERENCE) |
| FIFO full: further loads ignored | `hsi_lost` += 1 | HWREF 5-24: "subsequent FIFO load requests are ignored" | **Match (FACT)** |
| FIFO → holding register transfer, data-available interrupt (pending bit 3) and I/O status b2 | immediate, at the capture or at the 0x0D read | HWREF 5-25 (PDF 81): "minimum and maximum latency time for generation of the 'Input Data Available' interrupt and status bit from the occurrence of an HSI transition is 42 to 58 machine states ... if the FIFO stack and input holding registers are empty or 2 machine states after the HSI data holding register is read if the stack contains data" | **Difference.** The emulator is 42-58 states early: 10.5-14.5 / 8.4-11.6 / 7-9.7 µs. A9L's HSI0 ISR tests b2 once (`jnb B2,Ra,273b` @2736). It reaches that test about 23 (entry, external stack) + PUSHP + 5 + ~9 + 4 states after acceptance by SM counts, i.e. near or past 58. On silicon the PIP is normally read in the same ISR, as in the emulator; otherwise the 1 ms HSO1 path reads it (INFERENCE from LST and SM state counts) |
| Which read pops the holding register | a read of 0x0D alone | HWREF 5-25 says both ways (see `research/05-hardware-io/hsi-sti-sto.md` C2) | **INFERENCE (strong), as already resolved there:** A9L's warm-reboot flush loop reads only 0x0D (@20f2-20f9) |
| Minimum spacing of successive port reads | none | HWREF 5-25: "The minimum time interval for successive HSI port reads is 12 machine states" | **Not modelled.** A9L's flush loop `jnb; ldb R0,Rd; nop; sjmp` is wider than 12 states (INFERENCE from SM counts) |
| HSI0/HSI1 interrupts regardless of mask | yes, pin 0 → bit 7, pin 1 → bit 6 | SM 5-15 (PDF 247), HWREF 5-25 | **Match (FACT)** |
| HSI0/HSI1 edge polarity | both edges (`hsi_irq_rising_only` false) | HWREF Table 5-6 (5-37, PDF 93) and SM Table 5-5 (PDF 259): "transition, in either direction". HWREF 5-3.11.1 (5-39, PDF 95): "The transition detector ... detects the rising-edge". Cloud p.10: "A positive transition from any one of the sources sets a corresponding bit". HWREF 5-38/SM 5-34: the mask anomaly is triggered by "any low-to-high signal transition occurring on either the HSI0 pin or the HSI1 pin" | **CONFLICT.** A9L does not decide it: its HSI0 ISR only reads the FIFO, and the falling edge is processed from the FIFO entry either way (`research/05-hardware-io/engine-sim-a9l.md` §1). Effect if silicon is rising-only: the falling-edge entry (PIP high time, signature PIP) is read up to 1 ms later, by the 1 ms tick, instead of in an HSI0 ISR. Period and high-time arithmetic do not change (the tags are the same). The switch does change A9L's golden traces (mutation M14, §9). Settled by: a logic-analyser capture on a running module (HSI0 edge against the next fetch from 0x272B), or a strategy whose HSI0 ISR does work only on one level |
| Reset: FIFO, mask, holding registers cleared; sample register follows pins | yes | HWREF 5-25, Table 5-9 | **Match (FACT)** |
| Pause mode | — | HWREF 5-25 | Not modelled (no PAUSE pin) |

### 2.4 HSO port
| Item | Emulator | Document | Verdict and effect |
|---|---|---|---|
| Command format: bits 0-3 channel, bit 4 level, bit 5 interrupt #1, bits 6-7 not stored | yes (periph.rs:478, 711-726) | HWREF Fig 5-14 (5-27, PDF 83), 5-28 | **Match (FACT)** |
| Channel F → interrupt #2 (bit 0) | yes | HWREF 5-27; Table 5-6 | **Match (FACT)** |
| Channels A-E without bit 5 | no interrupt | Fig 5-14: interrupt #1 "if coded in a command with bit 5 set". Text 5-27: A-E "will generate an 'Output Interrupt #1' ... if written to the port". Table 5-6: "also is generated if output commands are written ... for channels 10 thru 14" | **CONFLICT** (as `hsi-sti-sto.md` C19). No effect on A9L: every channel-A command it writes is 0x2A, bit 5 set (@2124, @25c2, @3490; LST) |
| Time-then-command order; the command write loads the CAM with the time in 0x0E/0x0F at that moment | yes | HWREF 5-28 (PDF 84) | **Match (FACT)** |
| Full CAM: the command waits in the holding register; a second write overwrites it; the time is taken when it moves in | yes (periph.rs:479-484, 703-708) | HWREF 5-28: "Writing data to a full buffer will over-write a command that is waiting"; Table 5-8 b0 | **Match (FACT)** |
| I/O status b0 | set only while the CAM holds 12 or the holding register is occupied | HWREF 5-28, Table 5-8 (PDF 99): "Upon writing the buffer, this bit is set ... The buffer then transfers the word into the first available empty word location", and the holding buffer needs "twelve machine state times ... to have access to all stack word locations" (5-29); "set one machine state after the buffer becomes full ... cleared one machine state after both the buffer and stack are not full" | **Difference.** On silicon b0 reads 1 for up to ~12 states after every write, even with free slots (INFERENCE from 5-28/5-29). In the emulator it never does. A9L tests b0 before each write (@2413) and diverts to its software queue when set. Its writes are far more than 12 states apart (each goes through Send_HSO_Cmd), so there is no A9L effect (INFERENCE) |
| Design level | b0 = CAM full or holding register full | HWREF 5-28 and Fig 5-22 note 1: before design level "E" (40-pin step "D"), b0 shows the holding buffer only | Emulator = step E and later. Unknown per module |
| Matching | on each timer increment, every entry whose time equals the new count fires, is removed, and sets its pin at that state | HWREF 5-28/5-29 (PDF 84-85): one slot reaches the comparator each state, so all 12 are checked within one count; "When all twelve word locations in the stack have been processed, the port outputs ... are allowed to change state"; "A maximum time delay of one master I/O timer count exists between the compare operation and a change in the state of the port's outputs. Thus, the time-tag written into the port ... should be one master I/O timer count less than the actual count" | **Difference: pins change 0 to 1 count early.** A9L writes `HSO_Time = HSO_time - 1` (@241B; LST), Ford's correction. So on silicon its edges land on the count it wanted, and in the emulator one count before it. Both edges of a pulse move together, so widths are unchanged. Spark and injection start are early by ≤ 3.0 / 2.4 / 2.0 µs (FACT doc and code; size INFERENCE, 0-12 states) |
| Interrupts from a fired command | pending bit set at the match state | HWREF 5-29: "output from the port one machine state after the command is decoded" | Difference of a few states, inside the same count (INFERENCE) |
| Lead time | a command whose time is the next count fires at the next increment | HWREF 5-29: the command "must be in the stack at least one master I/O timer count before it can be processed ... must be in the port's holding buffer at least two master I/O timer counts before the output event" | **Difference.** With a lead of under 2 counts, silicon misses the match and the event waits a full wrap: 65,536 counts = 196.6 / 157.3 / 131.1 ms (Table 5-4). The emulator fires it (INFERENCE: the comparator matches equality only). A9L forces a lead of at least 12 counts (`cmpw R84,c ... HSO_time = Reftime + d` @23e3-240b) and 3 counts at init (`ad3w Re,R6,3` @211f). No A9L effect (FACT, LST) |
| Two commands for one channel with opposite levels at the same count | applied in order; `hso_records` and the edge ring record a set and a clear at the same state (a zero-width pulse) | HWREF 5-28/5-29: outputs change only after all slots are processed, "This allows a pending output event except Interrupts to be cancelled by writing the opposite event to the stack" | **Difference.** No pulse occurs on silicon. A plant that counts `sets` or reads the edge ring (ignition.rs) would count a spark that silicon never made (FACT code, HWREF). The emulator applies writes in write order; silicon uses slot order. Which level wins on silicon when slot and write order differ is UNKNOWN; settled by a silicon test |
| Interrupt in a cancelled command | still raised | SM 5-34 (PDF 266): an interrupt in a queued command "cannot be cancelled" | **Match (FACT)** |
| Reset: CAM cleared, pins low | cleared | HWREF 5-29: "the output holding buffer and output command stack are cleared". Table 5-9 (PDF 102): "Output Carousel Stack: Indeterminate" | **CONFLICT within HWREF.** The emulator follows 5-29. No A9L effect: it writes a fresh schedule after reset |
| Output resolution | 12 states | HWREF 5-29: "the time-resolution of an output is equal to 12 machine states" | **Match (FACT)** |

### 2.5 A/D converter
| Item | Emulator | Document | Verdict and effect |
|---|---|---|---|
| Start: write channel to 0x04 | b3 cleared at once; result 176 states later; pending bit 2 and b3 set | HWREF 5-34 (PDF 90): "it takes 2 machine states from the moment the channel number is written ... to the start of the conversion process and the clearing of bit 3"; Table 5-8 b3 note | **Difference of 2 states** in when b3 clears. No A9L effect: the first b3 test comes after at least one more instruction (`ad3b R4,...` then `jnb B3,Ra` @2233-2239; LST) |
| Conversion time | 176 states from the write | HWREF 5-35: "176 machine states starting from input channel selection" | **Match (FACT)**: 44.0 / 35.2 / 29.3 µs (Table 5-4) |
| Second command during a conversion aborts and restarts | yes | HWREF 5-34 | **Match (FACT)** |
| Channels 13-15 read analog ground | 0 | HWREF 5-34 | **Match (FACT)** |
| Result format: 0x04 = b7-6 result LSBs, b5-4 zero, b3-0 channel; 0x05 = 8 MSBs | yes | HWREF Fig 5-19 (5-34), 5-35 | **Match (FACT)** |
| Word read of 0x04 | low byte from 0x04, high byte from 0x05 | HWREF 5-35 (PDF 91): "A word-read of the registers results in the eight MSBs being read as data FF while the eight LSBs are read correctly" | **Difference (FACT).** A9L uses byte reads only (`an3b R34,R4,f0`, `ldb R35,R5` @2247-224b, @28a7-28ab, @2d2c-2d30; LST). No A9L effect |
| Input sampled | the input value at completion | HWREF 5-33: no sample-and-hold; the input must stay within ±½ LSB during the conversion | Equivalent for inputs that do not change within 176 states |
| Reset | command and result kept; idle (b3 = 1) | HWREF 5-36, Table 5-9: indeterminate, not clearable; idle | **Match (FACT)** |

### 2.6 Watchdog
- **How it expires.** The emulator counts states since the last write to 0x05 and expires when the count exceeds 49,152 (periph.rs:674-680). It then resets at once (cpu.rs:646).
- **The hardware rule.**
  - FACT (HWREF 5-43, SM 5-7): a 4-bit counter, cleared by a reference, clocked by the carry out of timer bit 7. That is one clock every 256 counts = 3,072 states.
  - It expires on the 16th clock, so the time from the reference to expiry is 15 to 16 clock periods, 46,080 to 49,152 states, depending on where in a 3,072-state period the reference fell.
- **Difference:** the emulator always allows the maximum. A strategy that services the watchdog every 46,080-49,152 states never resets in the emulator but resets on silicon for part of the timer phase.
  - The window is 3,072 states: 0.77 / 0.61 / 0.51 ms.
  - A9L kicks 3,769 times in a 4 s bench run (rom-demand `data/demand_2pip_1500rpm_4s.tsv`, `wd_kicks`), about 5,300 states apart on average.
  - Stronger evidence: with the limit cut to 46,080 (mutation M5, §9), every A9L test that asserts `watchdog_resets == 0` still passes (KOEO, engine, EDIS, session, bench). So no tested A9L path leaves more than 46,080 states between kicks. No A9L effect (FACT run).
- **Reset pulse.**
  - HWREF 5-44/5-45: the watchdog holds RESET low for 2 states, then a 5-state reset sequence runs before the fetch from 0x2000.
  - The emulator resets in zero states. The difference is 7 states, once per watchdog reset.
- **What services it.**
  - The emulator counts writes only (periph.rs:463-467). SM 5-35 (PDF 267): "times out if software does not write to it".
  - HWREF 5-44 and SM 5-7: "software must reference the timer's address location ... any instruction address mode can be used". SM's examples are `CLRB 5`, `LDB 0,5`, `INCB 5`, `LDB FFFF(0),5` and `DJNZ 5,LOOP`, all of which write 0x05.
  - **CONFLICT** on whether a read (0x05 is also the A/D high byte) services it. If reads did, any strategy that reads A/D results would be serviced by them.
  - No A9L effect: A9L writes it.
  - Settled by: silicon, or an image whose only references to 0x05 are reads that still runs on a module.
- **Pause mode** clears and stops the watchdog. Not modelled.
- **Board-level watchdog (Cloud p.25).** A CPU output retriggers a monostable on the board, and LOS (limited operating strategy) takes over if it stops. The A9L LST names LSO bit 6 "CPU_OK watchdog". This is outside the 8061 and not modelled; the emulator only logs LSO changes.

### 2.7 I/O status writes
- **Emulator:** every write to 0x0A is ignored and counted (periph.rs:473).
- **Document:**
  - HWREF 5-42 (PDF 98): "Bits 4 ... and 5 ... can be read and written; however, writing these bits is not recommended. Writing data to bits 0 thru 3 and bits 6 and 7 will not affect status conditions".
  - Fig 5-22 note 2: "Only bits 4 and 5 can be written".
- **Difference:** a write to b4/b5 changes them on silicon. It would change the level the controller uses for nesting (INFERENCE). Effect only on a strategy that writes 0x0A (`io_status_writes` counts them).

### 2.8 LSO (0x02) and BIDI (0x03)
| Item | Emulator | Document | Verdict and effect |
|---|---|---|---|
| LSO latch: read returns the latch, outputs change "without any delay", reset clears | yes | HWREF 5-30 (PDF 86) | **Match (FACT)** |
| LSO change time in `lso_log` | the state at the start of the writing instruction | The write happens in the instruction's last states (SM 3-170) | **Difference:** log stamps are early by less than one instruction (4-13 states typical). The STO decoder (`sto.rs`) works in 0.5 s cells, so no effect there (INFERENCE) |
| BIDI: bits 0-1 only; bits 2-7 read 1; a pin reads low if latch or outside pulls it low; reset → output, low | yes | HWREF 5-31/5-32 (PDF 87-88); Table 5-9 "111111XX" | **Match (FACT)** |
| BIDI write-to-pin and write-to-read latency | none | HWREF 5-32: "It takes up to 12 machine states for data written into the port to transfer to the port's outputs"; SM 5-34: "a minimum wait of 12 machine states ... The port's outputs are updated at the start of a master I/O timer count period" | **Difference:** outputs and read-back are 0-12 states early (≤ 3.0 / 2.4 / 2.0 µs). A read within 12 states of a write returns the new value in the emulator and "old or spurious data" on silicon |

### 2.9 External interrupt and the CART (cart.rs)
- **The INT pin.**
  - FACT (HWREF Table 5-6, 5-37, PDF 93): "generated on the rising-edge of a signal applied to the 8061's external INTERRUPT (INT) input. The applied signal must remain high at least 2 machine states after the rising-edge".
  - FACT (HWREF 16-3.2.12, 16-16, PDF 362): the CART "output[s] a high INTERRUPT (INT) signal ... for approximately 4 to 5 CART crystal cycles or approximately 800 to 1000 nanoseconds".
  - 800 ns is 3.2 / 4.0 / 4.8 states at 12 / 15 / 18 MHz, all at least 2. So every CART pulse is one valid rising edge, which sets pending bit 4 once.
  - The UNKNOWN in `Cart::advance` (cart.rs:699-701, "whether the 8061 input is edge or level sensitive") is settled by these two pages, and the model's choice is right (FACT).
- **The CART's own time.** The CART crystal is converted to CPU states with the fixed 5 M states/s. That is right for a 15 MHz CPU and off by the crystal ratio otherwise (§7).
- **Interrupt granularity.** CART events are applied at instruction granularity (documented in cart.rs:43-47), the same as every other peripheral.

### 2.10 The bus (bus.rs) and the CART constants (cart.rs)
| Item | Emulator | Document | Verdict |
|---|---|---|---|
| 0x0000-0x0001 zero register; 0x0002-0x000F SFRs | reads 0, writes ignored; SFRs go to `Periph` | SM Fig 5-6 SFR map (cited in periph.rs); HWREF Fig 5-11, 5-14 and the register pages above | **Match (FACT)** |
| Word access at an odd external address | first byte at X, second at X ^ 1, so the bytes come in reverse order (bus.rs:248-258; labelled INFERENCE there) | SM 5-34 (PDF 266): "all word target addresses referencing operand locations in external memory must always reference the low byte of the word location. If the high byte is referenced, the operand's bytes are read or stored in reverse order" | **Match. FACT**, not INFERENCE |
| Odd word access inside the register file (< 0x100) | linear (X, X+1), counted in `odd_word_internal` | SM 5-34 covers external memory only; HWREF 5-48: "all 16-bit words must be aligned on even addresses" | **UNKNOWN** for on-chip; settled by silicon or by a ROM that does it and depends on the result. Effect only where the counter is non-zero |
| 0x0900-0x09FF I/O window | registered read-only input ports, the CART when attached, otherwise RAM | HWREF Table 2-4: "0900-09FF Reserved for I/O and CART Expansion", 0x092F off-chip bidirectional port, 0x0930 hardware calibration select | The off-chip ports are modelled only as fixed input levels; no output side and no timing (not modelled) |
| M-Bus cycle timing | none (flat memory) | HWREF App. A | Its cost is what §5 measures as the external-operand states |
| CART slot, character and frame constants | `SLOT_BITS` 24, `UART_BITS` 11, `IW_COUNT` 15, baud 2400·2^n | HWREF ch. 16 (`<scratch>/hwref16.txt` lines 177, 186, 216, 235, 429, 754): "ONE SLOT (CONSISTS OF 24 BITS ...)", "Standard 11-Bit Character Format: Start Bit, 8 Data Bits, 2 Stop Bits", "up to fifteen information words", "2400, 4800, 9600, and 19200" | **Match (FACT)** |
| CART INT pulse into the 8061 | each pulse sets pending bit 4 once | §2.9 | **Match (FACT)**; settles the UNKNOWN at cart.rs:699-701 |
| Other cart.rs UNKNOWNs (reads of 0x29-0x2B, test status 0x3A-0x3D, UART characters in CART mode) | as documented in cart.rs | — | Not re-verified in this audit; they carry no timing |

---

## 3. Things the 8061 model does not have

| Item | Document | Effect |
|---|---|---|
| Pause mode (PAUSE pin, calibration console) | HWREF 5-46/5-47 | none for a bench run without a console |
| HSO interrupt #2 is reserved for the calibration console | HWREF Table 5-6: "Do not use this interrupt if the console is used" | none; A9L uses channel F (@2779, @27bc, @84d4) for its own software interrupts |
| M-Bus timing, slave program counters | HWREF App. A | not timing-visible to code apart from state counts (§5) |
| 40-pin parts (HSI0-2, HSO5-9, A7-A12 only) | HWREF Fig 5-10, 5-13, 5-18 notes | the model always has all pins |
| Board watchdog / LOS | Cloud p.25 | §2.6 |
| Silicon step differences (DI latency before step D, I/O status b0 before step E) | SM 5-34; HWREF 5-28 | §2.4, §4.2 |

---

## 4. Interrupts and their latency

### 4.1 PSW.I on vectoring and RETI
- **Emulator:**
  - Vectoring pushes PC only and leaves PSW.I set (cpu.rs:15-20, 655-667).
  - RETI pops PC, pops one in-service level, and leaves PSW.I alone.
- **Documents:**
  - SM 3-123 (PDF 165), the RETI page: "8061: clear the Interrupt Priority Level bit (bit 5) and restore the previous state of the Interrupt Status bit (bit 4) ... 8065: re-enable interrupt service by setting the Interrupt Service Enable bit". Operation for the 8061: "(PC) ← ([SP]); (SP) ← (SP)+2; I/O Status Register b5 ← 0; ... b4 ← Restore previous state."
  - SM PDF 26: "The 8065 return from interrupt instruction re-enables interrupt service via PSW bit 15 following the instruction's execution, whereas, the 8061 instruction does not."
  - HWREF Table 5-3 (5-17, PDF 73) says I "is also cleared upon interrupt vectoring" and RETI sets it.
- **ROM:**
  - Every A9L ISR tail checked ends `di ; popp ; reti` (@2728-272a, @274b-2750; LST).
  - A9L also executes EI at base level (@2147, @2232 on every Read_AD pass, @37e4, @3cf3 and others; LST). So A9L alone does not show whether vectoring clears I: base-level EIs would repair it.
- **Verdict.**
  - "RETI does not set I on the 8061": FACT (SM 3-123, SM PDF 26). The emulator matches.
  - "Vectoring does not clear I": INFERENCE (strong).
    - SM 5-11 (PDF 243) and SM 5-31 (PDF 263) require every 8061 ISR to execute DI before its POPP. Ford's reason is that a 1→0 change of I by POPP "may cause the 8061 to either initialize, or fetch and ignore the next program instruction byte".
    - That DI does something only if I can still be 1 inside the ISR. If vectoring cleared I, the DI would always be redundant, so vectoring leaves I set.
    - The emulator matches.
  - HWREF Table 5-3 (I cleared on vectoring, set by RETI) is in CONFLICT with SM on both points. HWREF 5-48 itself names SM as "the authoritative reference source to the instruction set".
- **Nesting.**
  - The emulator lets a high-level interrupt nest in a low-level ISR without EI. HWREF Fig 5-21 (5-40) shows exactly that.
  - **Match (FACT).**

### 4.2 When an interrupt is taken
| Case | Emulator (cpu.rs) | Document | Verdict and effect |
|---|---|---|---|
| General | Polls at the end of each instruction, using pending bits set during it (cpu.rs:652-667) | SM 3-170 (PDF 212): "At the beginning of most instruction cycles, the microprocessor sequentially interrogates the PAUSE input signal, the RESET input signal, and the interrupt controller ... and takes appropriate action ... at the beginning of the next instruction cycle". HWREF 5-44: interrogation "at the beginning of each opcode fetch". SM 5-31: "acknowledged at the beginning of the next opcode fetch time" | **Difference (INFERENCE).** On silicon an event must be pending when an instruction starts to be serviced after that instruction; one that arrives during instruction N is serviced after N+1. The emulator services it after N. So the emulator is early by one instruction: typically 4-13 states, up to 42 (NORM). That is 1-3.3 / 0.8-2.6 / 0.7-2.2 µs typical |
| After EI | holdoff 3: the interrupt follows the 2nd instruction after EI | SM 3-67 (PDF 109): "8061: ... interrupt service is not enabled until after the execution of the 1st instruction following the EI instruction. Hence, interrupts are not serviced until the 2nd instruction following the EI instruction. 8065: ... ensures interrupt service during the execution of the 1st instruction immediately following the EI instruction" | **Difference (INFERENCE, strong).** The 8065 sentence puts the 8065's service in the slot of the 1st instruction. Read the same way, the 8061's is in the slot of the 2nd, i.e. after the 1st. That is also what the sampling rule above gives. Ford's own wording backs this: SM 3-60 calls the DI case servicing "between the DI instruction and the next instruction", and SM 5-11 calls the same event servicing "during the next instruction's execution". So in Ford's usage "serviced during instruction N" means "taken just before N". The emulator is one instruction late here. `tests/cpu_semantics.rs::interrupt_entry_latency_and_reti` pins the emulator's reading ("interrupt serviced after the 2nd instruction following EI") |
| After DI | I cleared at once; no interrupt after DI | SM 3-60 (PDF 102): "8061: ... an interrupt may be serviced between the DI instruction and the next instruction but not thereafter". SM 5-34 (PDF 266): this "restriction is applicable to all 8061 silicon prior to step 'D' level" | **Matches step D and later; not modelled for earlier silicon.** A9L carries the old-silicon cure (`di ; nop` @223c-223d; `di ; nop ; popp` @279b-279d) |
| After RETI | holdoff 2: one instruction runs before any interrupt | SM 5-31 (PDF 263), HWREF 5-41: "does not test for pending interrupts so that the next instruction ... is executed before another interrupt is serviced" | **Match (FACT)**; pinned by `cpu_semantics::reti_runs_one_instruction_before_the_next_interrupt` |
| After POPP that sets I | holdoff 2 | SM 5-11 (PDF 243): DI clears I "on the fourth machine state of the POPP", which loads the PSW "during the last machine state" | **Consistent with the sampling rule (INFERENCE)** |
| Priorities, nesting, same-level ordering | as HWREF | HWREF 5-39/5-40, Fig 5-21: after a same-level ISR ends, "one instruction in the base-level program would be executed before the pending interrupt" | **Match (FACT)** |
| In-service level as a stack (periph.rs:206-208) | Vec of levels | HWREF 5-41 describes one internal save of b4 and b5; Fig 5-21 returns correctly through two levels | Equivalent for the two levels that exist (INFERENCE from Fig 5-21) |

### 4.3 Cost of entry and exit
- **Emulator:** interrupt entry costs 21 states (cpu.rs:663-664) and RETI 12 (cpu.rs base_states).
- **Documents:**
  - Entry: 21 with an internal stack, 23 with an external one (pocket C10, quoted in `research/03-instruction-set/interrupt-vector.md` §2.3).
  - RETI: "12 if stack internal. 16 if stack external" (SM 3-123, PDF 165).
  - POPP loads the PSW "during the last machine state of its execution (ninth or twelfth state)" (SM 5-11).
- **A9L's stack:**
  - The base-level stack is at 0x048C: `ldw R10,48c` @214b, external RAM.
  - Its ISRs switch to an on-chip stack at 0x72 (`ldzbw R10,72` @2733, @25cd) and switch back before `popp ; reti` (@2720).
  - So entry, POPP and RETI all use the external stack.
- **Difference (FACT, SM + LST):**
  - Each interrupt taken from base level costs 2 (entry) + 3 (POPP) + 4 (RETI) = 9 more states than the emulator charges.
  - That is 2.25 / 1.8 / 1.5 µs, plus the external-operand costs inside the ISR (§5).

---

## 5. Instruction timing (one paragraph, not a full audit)

- **The emulator's coarse "T1" costs follow SM's internal-operand column, not exactly.** Its costs (cpu.rs:705-747) take one number per form; SM gives two.
  - SM LDW page (3-94/3-95, PDF 136-137):
    - direct 4, immediate 5;
    - indirect 6/11, indirect auto-increment 7/12;
    - short-indexed 6/11, long-indexed 7/12.
  - The emulator charges LD 4 + mode = 4, 5, 6, 7, 7, 8:
    - right for internal operands in the first four forms;
    - 1 state high for both indexed forms with an internal operand;
    - 4-5 states low for every external operand.
  - Other SM pairs:
    - PUSHW short-indexed "11/15 if stack internal, 15/19 if stack external", long-indexed "12/16 ... 16/20" (PDF 162-163); the emulator charges 8 + 3 = 11 and 8 + 4 = 12;
    - RETI 12/16 (PDF 165);
    - interrupt entry 21/23.
  - INFERENCE (strong): the second number in "a/b" is for an operand in external memory. The PUSHW page states the pairing for the stack, and SM 3-15 defines "External" and "Internal" as off-chip and on-chip memory.
- **Consequence.** Every reference to external RAM (0x0100 and up) or to ROM data through a pointer (calibration lookups) takes 4-5 states more on silicon than in the emulator, and so does every push or pop on an external stack.
  - The strategy's code runs faster against the master timer in the emulator than on silicon.
  - This shows up as more background loops per ms, shorter ISR service times, and fewer overrun conditions.
  - The size depends on the instruction mix. Measuring it needs an operand-location count over a run, which was not made here.
  - The longest instruction is NORM at up to 42 states (SM 3-170). The emulator charges 8 + shift count, at most 39.

---

## 6. The 8065 path (cpu65.rs, bus65.rs)

`step_8065` advances the 8061 `Periph` (cpu65.rs:596-597). Every 8065 port therefore behaves as the 8061 port above, except where `bus65.rs` overrides it.

| Item | Emulator | Document (HWREF ch. 6) | Verdict and effect |
|---|---|---|---|
| Master I/O timer rate | 1 count per 12 states (8061 `TIMER_PRESCALE`) | Table 6-8 (6-25, PDF 157): "One Master I/O Timer Count = 96 divided by crystal frequency" = 32 states; also PDF 170, 173 ("once every 32 machine states") | **Difference (FACT).** The 8065 timer runs 32/12 = 2.67 times fast against the code. Every HSO time, HSI tag and software tick on an 8065 image is compressed by that factor. Its 1 ms tick happens every 0.375 ms of executed code |
| Timer width | 16 bits; 0x13 (high byte) reads 0 | 24 bits; 0x13 is the high byte (PDF 146, 164) | **Difference (FACT).** An 8065 strategy that extends time through 0x13 sees a constant 0 |
| A/D | 176 states, immediate pipeline only; timed A/D command stored, never run | 174 states (Table 6-8 note 6); immediate and timed pipelines; timed done flag in IOS b6 | **Difference of 2 states**; the timed pipeline is not modelled (bus65.rs:141, 310-311) |
| HSI FIFO | 11 + holding (8061) | 15 × 24 bits (Fig 6-7, PDF 158; PDF 161: "Up to fifteen 24-bit words") | **Difference (FACT)** |
| HSI capture | any edge, any time | "sampled and captured only at the end of a 32 machine state window"; minimum signal 32 states; per-channel rising or either-edge mode (PDF 158, 163) | **Not modelled** |
| IOS b1 (`ios65`, bus65.rs:296) | set when `hsi_queued() >= 12` | "3 or fewer of 15 free" (Table 6-21 per the bus65 comment) | The comment "it never sets until V2" is wrong: 11 FIFO + 1 holding = 12 reaches it, so b1 sets when the 8061 FIFO and holding register are both full (FACT, code) |
| HSO CAM | 12 slots, 8061 rules; 0x1B reads 0x1E always | 32 time slots (PDF 173: TS#0-25 standard, TS#26-29 standard or event counters, TS#30-31 timers), i.e. 30 for output data (PDF 134: "increased from twelve to thirty"; reset used-slot count 0x1E). PDF 166 says "29 General Purpose Time-Slots": CONFLICT within HWREF, 30 by three statements. Auto- and manual-load modes; alternate 16-bit timer (PDF 173-177) | **Difference (FACT)**; listed as plan phase V2 in `bus65.rs` |
| Interrupts | never taken (cpu65.rs:29, 307-309) | 8065 interrupt controller, HSO-generated vectored interrupts (SM PDF 291, 302) | **Not modelled.** No ISR runs on an 8065 image |
| Watchdog | 16 counts of timer bit 7 overflow, at 32 × 256 states; first write enables it; byte read or write services it; 0x1B b6 flag | Table 6-8 notes 4-5; §6-5.17 | **Match (FACT).** Its clock is a separate counter at the correct 32-state rate, not the (wrong-rate) `Periph` timer |
| Crystal | 5 M states/s | max 20 MHz (Table 6-8); per module not stated | Not this step's question. The method of rom-demand §1 (1 ms tick and RPM constants in timer counts) would settle it per image once the 32-state timer is modelled |
| CART | not routed on the 8065 bus (cart.rs:16-17) | P3M uses page 0x0F00 (cart.rs header) | **Not modelled** |

---

## 7. The crystal: fixed at 15 MHz for every image

**What is fixed (FACT, code):**
- `STATES_PER_SECOND` = 5,000,000 (periph.rs:42).
- No profile or image field changes it.
- The same literal appears in `ui/src/run_loop.rs:10`, `ui/src/machine.rs:1173` (`secs * 5e6`), `sto.rs:201-203` (test only), and the eec-run banner "@ 15 MHz" (eec-run.rs:256).
- `engine.rs:1309` documents the A9L pulse width as "× 2.4 µs".

**What the images need (FACT, rom-demand §1, ROM K tables and 1 ms tick constants):**
- 12 MHz: 87DA, 90DA, VP1, L2L, 8SD, DC/DE, LUX0, 0DDB, T23B, LA, LB2.
- 18 MHz: CBAZ0 HUG2, CZAW0 W4D2, CZAJL DZA1.
- 15 MHz: the rest.

**Why on-chip timing is unaffected (FACT, HWREF Table 5-4 notes 1-6):**
- The timer, the A/D, the watchdog, HSI/HSO resolution and instruction lengths are all fixed numbers of states.
- The emulator advances everything in states, so the ratio of code to timer, and every count a strategy reads from its own peripherals, comes out the same whatever the crystal.
- A 12 or 18 MHz image therefore runs internally exactly as on its own board.

**Where it breaks.** It breaks wherever a number of states is converted to or from seconds. Let f be the image's crystal in MHz.
- The emulator treats one state as 0.2 µs. On the real board it is 3/f µs.
- **Plant to ECU** (the plant schedules edges in seconds × 5 M: `engine.rs` `SPS`, `ignition.rs` `SPS`, `session.rs:627` `wave_half_period`, `harness.rs:167`).
  - The strategy measures a real period P as P × 5e6 / 12 counts and multiplies by its own count, 36/f µs. It therefore sees P × 15/f.
  - Engine speed reads f/15 of the plant's: **0.8× for 12 MHz, 1.2× for 18 MHz.**
  - FACT (run): rom-demand `data/rpm_word_scale.tsv` shows RPM×4 words on 7DAC, DC, VP1, 0DDB, LA, LA3 and LB2 reading 3.2 × RPM (4 × 0.8).
  - Every RPM-indexed table is then read at the wrong row, and RPM limits, fuel cut and idle targets act at a plant speed 1.25× (12 MHz) or 0.83× (18 MHz) of the intended one (INFERENCE).
- **ECU to plant** (HSO edges measured in states and converted to seconds: `engine.rs:992` injector ms, `ignition.rs:654, 847` spark and SAW widths in µs, `sto.rs:95` code-cell seconds, `session.rs` and UI times).
  - An output the strategy means to last W µs lasts W × f/15 µs of plant time: **0.8 W for 12 MHz, 1.2 W for 18 MHz.**
  - FACT (run): the channel-A 1 ms tick repeats every 0x1F7 counts on HUG2 and 0x1F6 on DZA1. That is 1.21 ms of emulator time for the 18 MHz builds, against 0x1A4 (1.008 ms) on A9L (rom-demand `data/demand_2pip_1500rpm_4s.tsv`).
  - Injector fuel mass in the engine model scales by the same factor.
  - Self-test code timing decoded in seconds scales by it too.
  - SAW widths decoded by an EDIS model with its own µs clock read 1.2× on DZA1 (a SAW image per rom-demand §2). W4D2 shows the same ch8 200/200 pattern in the same table, so it is probably SAW too (INFERENCE).
- **Spark angle** (INFERENCE).
  - The part of spark timing the strategy computes as a fraction of the measured period scales consistently, so the angle is kept.
  - Fixed-time parts are not kept: dwell, dead times, the HSO one-count lead and any µs constant.
  - Neither is anything looked up by the misread RPM.
- **CART** (own 4.9152 MHz crystal; `cart.rs` `xtal_at` / `states_at` divide by 5 M).
  - A bit at 2400 baud is 2,083 states in the emulator, against 1,667 on a 12 MHz board or 2,500 on an 18 MHz board.
  - The strategy's tick-based timeouts and schedules around the link are off by 15/f.
  - DC (12 MHz) has a CART schedule that its calibration switches off (`research/06-diagnostics/dcl-research/cart-register-map.md` line 15), so DC has no effect today (FACT).
- **DCL host timeouts** (`dcl.rs:660, 779, 827`) are in emulator seconds, and the same factor applies.
- **Watchdog and A/D** are in states. They are unaffected inside the chip, but their real-time values (Table 5-4) are those of the image's own crystal, not 15 MHz.

**What would fix it.**
- Make `STATES_PER_SECOND` a per-image value (as `docs/plans/eec-v.md` P4 and K9 propose for the 8065).
- Use the rom-demand §1 table, from the K table or the channel-A period, which settles each EEC-IV image's crystal (FACT).

---

## 8. Summary table of differences and their size

| # | Difference | Size (states) | 12 / 15 / 18 MHz | Who sees it |
|---|---|---|---|---|
| D1 | Fixed 5 M states/s | factor 15/f | ×1.25 / ×1 / ×0.833 on all plant-facing times | every 12 and 18 MHz image (§7) |
| D2 | One cost per form (internal-operand column; indexed forms 1 high) | +4-5 per external operand or external stack operation, −1 per internal indexed operand | 1.0-1.25 / 0.8-1.0 / 0.67-0.83 µs each | all images; code runs fast against the timer (§5) |
| D3 | HSO pin at the compare, not one count later | 0-12 | ≤ 3.0 / 2.4 / 2.0 µs early | every HSO edge (§2.4) |
| D4 | Interrupt sampling at instruction end | one instruction (4-42) | ~1-10 / 0.8-8.4 / 0.7-7 µs early | every interrupt (§4.2) |
| D5 | EI latency | one instruction late | as D4 | code after EI (§4.2) |
| D6 | HSI data-available and b2 at once | 42-58 | 10.5-14.5 / 8.4-11.6 / 7-9.7 µs early | HSI readers (§2.3) |
| D7 | HSI tag fixed +2 | 0 or 1 count | period jitter absent | HSI period math (§2.3) |
| D8 | Interrupt entry 21 and RETI 12 with an external stack | 2 + 4 (+3 POPP) per ISR | 2.25 / 1.8 / 1.5 µs per ISR | A9L (stack 0x048C) (§4.3) |
| D9 | Watchdog at the maximum | up to 3,072 more | 0.77 / 0.61 / 0.51 ms | strategies kicking near 46k states (§2.6) |
| D10 | HSO lead below 2 counts still fires | 1 wrap avoided | 196.6 / 157.3 / 131.1 ms | none in A9L (§2.4) |
| D11 | I/O status b0 pulse after a write | ≤ 12 | — | none in A9L (§2.4) |
| D12 | Zero-width HSO pulse on cancelled events | — | — | plant counters (§2.4) |
| D13 | BIDI latency | 0-12 | ≤ 3.0 / 2.4 / 2.0 µs | BIDI read-back (§2.8) |
| D14 | A/D b3 clears 2 states late; word read of 0x04 | 2 | 0.5 / 0.4 / 0.33 µs | none in A9L (§2.5) |
| D15 | Interrupts never lost on a read-modify-write of 0x09 | — | — | strategies writing 0x09 at run time (§2.2) |
| D16 | 8065 timer 12 states/count, 16 bits; CAM, FIFO, A/D, interrupts | ×2.67 | — | every 8065 image (§6) |

---

## 9. Which tests pin these values

**Method.**
- `emulator/` (3ac0a0a) was copied to `<work>/mut/emulator` and to three worker copies `<work>/mut/w1..w3/emulator`. `research/` was linked from the main checkout, and the `ui` crate was left out of the workspace.
- One constant was changed at a time ([`../tools/scripts/mutate.sh`](../tools/scripts/mutate.sh)), with `CARGO_TARGET_DIR=<work>/target-w<n>`. The baseline was `cargo test --workspace --release --no-fail-fast` with `CARGO_TARGET_DIR=<work>/target`.
- Logs are in `../runs/mutation/<id>.log`, diffs in `../runs/mutation/<id>.diff`, and the failing tests in `../runs/mutation/summary-w1.txt` to `summary-w3.txt`.
- Baseline: `../runs/mutation/baseline-test.log`.
- A test that uses a constant by name (`tick(AD_STATES)`, `0..HSO_CAM_DEPTH`, `WATCHDOG_COUNT * WATCHDOG_TICK_STATES`) moves with the constant and pins nothing. Only literals and whole-ROM goldens do.

**Mutation runs.**
- Each worker ran the `eec-emu` lib, bins and every integration test except `identity` (about 10 minutes each), plus `eec-bench`. Logs: `mutlogs/<id>.log`; failing tests per run: `mutlogs/summary-w{1,2,3}.txt`.
- Excluded as environmental:
  - The baseline itself fails 4 `ledger_format` tests in the copy (`consumers_match_the_gate_sites`, `every_profile_read_is_a_listed_consumer`, `no_hard_coded_a9l_in_production`, `profile_fields_are_read_only_in_scanned_forms`). Each panics at `ledger_format.rs:374` with "No such file or directory": the copy lacks a file those workspace scans open (FACT, `../runs/mutation/baseline-test.log`).
  - During the runs, main moved to ce48d12 (the any1-e4 merge), and the linked `research/` moved with it. An unmutated rerun against the new `research/` fails `ledger_format::refusals_name_the_line_and_field`, `ledger_gufb::definition_equals_the_frozen_rust` and `ledger_gufb::definition_from_the_ledger_matches_the_golden`, so those three are environmental (FACT, `../runs/mutation/ledger-unmutated.log`).
  - `ledger_catalogue::catalogue_ledgers_load` failed only in M2, M7 and M12, which ran at the same time on the three workers (the second run of each, during the merge). It passes both unmutated and with M2 reapplied (FACT, `../runs/mutation/ledger-unmutated.log`, `../runs/mutation/M2-ledger-rerun.log`), so it was a transient failure, not caused by those mutations.
  - `ledger_gufb::plant_and_readings_match_the_golden` is kept: it passed under M2, M3, M5, M7, M12, M13 and M15 in the same period.

| Id | Mutation | Tests that fail (FACT, run log) | Pinned? |
|---|---|---|---|
| M1 | `TIMER_PRESCALE` 12 → 11 | 28 tests, including `periph::tests::hso_pin_records_time_each_pulse_at_its_timer_match`, `periph::tests::scheduled_edges_are_tagged_with_the_timer_at_their_state`, `eec_iv_regression::eec_iv_images_match_the_pre_8065_baseline`, `ledger_gufb::plant_and_readings_match_the_golden`, `tfi_golden::stock_a9l_dyno_edge_trace_matches_main`, `a9l_koeo::a9l_koeo_clean_pass_with_valid_kam`, the `edis_a9l`, `engine_a9l`, `session_a9l`, `routines_a9l` and `dcl_link` runs | **Yes**, by unit-test literals and whole-ROM goldens |
| M2 | `HSO_CAM_DEPTH` 12 → 11 | none | **No.** The unit tests use the name, and no golden run fills 11 slots |
| M3 | `HSI_FIFO_DEPTH` 11 → 12 | `periph::tests::hsi_fifo_order_pop_on_data_read_and_overflow` | **Yes**, one unit test (literal 12 queued, 8 lost) |
| M4 | `AD_STATES` 176 → 174 | `edis_a9l::a9l_on_edis8_fires_at_saftot_from_800_to_6000_rpm`, `eec_iv_images_match_the_pre_8065_baseline`, `plant_and_readings_match_the_golden`, `stock_a9l_dyno_edge_trace_matches_main` | **Yes**, by goldens only (the unit test uses the name) |
| M5 | `WATCHDOG_STATES` 49,152 → 46,080 | none | **No** |
| M6 | `STATES_PER_SECOND` 5 M → 4 M | 33 tests, including `cart::tests::time_base_is_exact_crystal_cycles` (literal at cart.rs:1079), `ignition::tests::idm_heartbeat_with_the_engine_stopped`, `ignition::tests::tfi_without_spout_fires_at_the_pip_rise`, `session::tests::square_waves_and_the_inputs_readback`, both `a9l_koeo` tests, the `engine_a9l`, `edis_a9l`, `dcl_link` and `tfi_golden` runs | **Yes** |
| M7 | I/O status b1 threshold 8 → 9 | `periph::tests::io_status_live_bits_and_writes_ignored` | **Yes**, one unit test; no golden reaches 8 queued |
| M8 | HSI tag +2 → +1 | `periph::tests::{generator_time_tag_is_two_counts_after_the_edge, hsi_fifo_order_pop_on_data_read_and_overflow, scheduled_edges_are_tagged_with_the_timer_at_their_state}`, `plant_and_readings_match_the_golden`, `routines_a9l::routines_run_back_to_back`, `stock_a9l_dyno_edge_trace_matches_main` | **Yes** |
| M9 | Interrupt entry 21 → 23 states | `a9l_on_edis8_fires_at_saftot_from_800_to_6000_rpm`, `eec_iv_images_match_the_pre_8065_baseline`, `dcl_link::koeo_at_19200_depends_on_how_the_host_arms_its_words`, `plant_and_readings_match_the_golden`, `stock_a9l_dyno_edge_trace_matches_main` | **Yes**, by goldens only; no unit test states 21 |
| M10 | EI holdoff 3 → 2 (interrupt after the 1st instruction after EI) | `cpu_semantics::interrupt_entry_latency_and_reti`, `cpu_semantics::reti_runs_one_instruction_before_the_next_interrupt`, `eec_iv_images_match_the_pre_8065_baseline`, `engine_a9l::open_loop_lambda_matches_lambse`, `plant_and_readings_match_the_golden`, `routines_run_back_to_back`, `stock_a9l_dyno_edge_trace_matches_main` | **Yes.** The reading this report infers from SM 3-67 changes A9L's golden traces |
| M11 | RETI holdoff 2 → 1 | `reti_runs_one_instruction_before_the_next_interrupt`, `eec_iv_images_match_the_pre_8065_baseline`, `plant_and_readings_match_the_golden`, `stock_a9l_dyno_edge_trace_matches_main` | **Yes** |
| M12 | 8065 `WATCHDOG_TICK_STATES` 32 × 256 → 12 × 256 | `eec_v::p3m_watchdog_expires_in_its_checksum_loop`, `eec_v_core::watchdog_starts_on_a_write_to_0x05_and_is_serviced_by_a_read` | **Yes** (the range tests at eec_v_core.rs:357/458 use the names; these two do not) |
| M13 | `IOS_ALWAYS_ONE` 0xC0 → 0x80 | `periph::tests::io_status_reset_value_and_bidi_read`, `eec_iv_images_match_the_pre_8065_baseline` | **Yes** |
| M14 | HSI0/HSI1 interrupt on rising edges only (default) | `periph::tests::hsi0_hsi1_interrupt_regardless_of_mask_and_masked_pins_do_not_capture`, `plant_and_readings_match_the_golden`, `stock_a9l_dyno_edge_trace_matches_main` | **Yes.** The CONFLICT in §2.3 changes A9L's golden traces (INFERENCE on the cause: the falling-edge FIFO entries are read later), though not whether it runs |
| M15 | I/O status b0 ignores the HSO holding register | none | **No** |

`identity` (≈10 min a run) was not included in the mutation runs; it passes in the baseline (`baseline-test.log`).


**Unit tests in `periph.rs` that hold literals (FACT, source):**
- `hsi_fifo_order_pop_on_data_read_and_overflow`: 12 queued, 8 lost (FIFO 11 + holding); tags 102 and 202 (+2).
- `scheduled_edges_are_tagged_with_the_timer_at_their_state`: `600 / 12 + 2` (prescale 12, tag +2).
- `hso_pin_records_time_each_pulse_at_its_timer_match`: `100 * 12`, 3,000 states (prescale 12).
- `io_status_reset_value_and_bidi_read`: 0xC8, 0xFC.
- `io_status_live_bits_and_writes_ignored`: b1 at 8 FIFO items; b4/b5 0x30 and 0x10.
- `square_wave_generator_makes_captures`: `15_700 * 4 / 12`.
- `generator_time_tag_is_two_counts_after_the_edge`: +2.

**Interrupt timing (`tests/cpu_semantics.rs`):**
- `interrupt_entry_latency_and_reti` pins the EI reading (after the 2nd instruction), PSW.I kept on vectoring, and in-service b4.
- `reti_runs_one_instruction_before_the_next_interrupt` pins the RETI rule.

**8065 watchdog (`tests/eec_v_core.rs:357, 458, 473`).** These use `WATCHDOG_COUNT` and `WATCHDOG_TICK_STATES` by name, so they pin the mechanism, not the 122,880 / 131,072 values. `eec_v_core.rs:301-302` pins the 8065 I/O status idle value 0x68.

**Pinned by nothing at all** (FACT, runs M2, M5, M15 and source):
- `HSO_CAM_DEPTH`;
- `WATCHDOG_STATES`;
- the HSO-holding-register term of I/O status b0;
- the DI behaviour (no mutation; no test steps across a DI with an interrupt pending).

---

## 10. Open items and what would settle them

| Item | Label | Settled by |
|---|---|---|
| HSI0/HSI1 interrupt on both edges or rising only | CONFLICT (HWREF Table 5-6 and SM Table 5-5 against HWREF 5-3.11.1 and Cloud) | logic-analyser capture on a running module, or a ROM whose HSI0 ISR depends on it |
| HSO channels A-E without bit 5 | CONFLICT (Fig 5-14 against text and Table 5-6) | a ROM that writes 0x0A-0x0E without bit 5 and needs the interrupt; none in A9L |
| Watchdog serviced by a read of 0x05 | CONFLICT (HWREF "reference" against SM 5-35 "write") | silicon, or an image that services it only by reads |
| HSO CAM at reset | CONFLICT (5-29 cleared against Table 5-9 indeterminate) | silicon; no A9L effect |
| Which level wins when one count holds opposite commands written out of slot order | UNKNOWN | silicon |
| Byte read of the master I/O timer | UNKNOWN (HWREF: word-read only) | silicon, or a ROM that byte-reads 0x06/0x07 |
| Whether two HSI edges within 16 states merge or queue | UNKNOWN (HWREF gives only the rate) | silicon |
| EI latency reading | INFERENCE (strong) from the SM 3-67 8061/8065 contrast | silicon trace with an interrupt pending at EI |
| Size of D2 in an A9L run | not measured | count external operands per instruction in an emulator run (all the data is in the decoder) |
