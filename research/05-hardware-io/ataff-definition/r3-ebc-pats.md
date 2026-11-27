# RUTH (ATAFF): the bus controller and PATS route (d) (RUTH full build R3, group B)

Research with runs, then code, 2026-11-27, branch `claude/busy-gauss-4n3rk0` at fc9ee7d (worktree
branch `worktree-agent-a14d4355544e577ba`). Labels: **FACT** = code bytes at the address given, or
a run; **INFERENCE** = reasoned, with what would confirm it; **UNKNOWN** = hardware the code cannot
show, or a path this pass did not read (said which). Addresses are `bank:addr`; image
`research/09-calibrations/ATAFF/roms/RUTH.bin`; calibration and the descriptor tables are bank 1.
Listings: `tools/ruthdis.py` over 2000-FF00 of banks 0, 8 and 9.

The chip's manual chapter is not in the corpus (HWREF ch. 18 "To Be Supplied", io-timing.md §8),
so **every chip-side meaning below is INFERENCE from what RUTH's code does with the register**; the
"code does" column is FACT. CDAN4's code uses the same helper, registers and descriptor form
(`research/06-diagnostics/pats.md` §3.4), which is the only cross-check there is.

## Summary

1. **The companion window holds an address/data bus controller (FACT for the access).** A byte to
   0x0F00 selects a register (bit 7 set: for writing), 0x0F01 is its data, and a data write moves
   to the next register, so a frame is one address byte and then its bytes. The word at 0x0F02 is
   a receive queue. RUTH takes the chip as present when register 0x54 reads 02, and only then
   unmasks priority 17 (section 2).
2. **A frame is written right-justified into registers 0x00-0x0F and sent by a write of register
   0x40 (FACT, all 22 descriptors).** The first byte of a descriptor is `0x80 | (16 - n)` for a
   frame of n written bytes. No descriptor holds RUTH's own address, so the chip adds it
   (INFERENCE; register 0x50 = 0x10).
3. **The priority-17 handler closes one frame per interrupt (FACT).** Register 0x44 bit 7 runs the
   message's callback; bits 5 or 6 close the message without it; bits 3 or 4, and register 0x45
   bits 7 or 1, make RUTH reset and re-probe the chip. Bytes 0xFA and 0xFC to 0x0F00 follow the
   reads of 0x44 and 0x45 (INFERENCE: acknowledge). The handler sends the next queued message.
4. **The PATS query is message 0x26, not 0x28 (FACT; settles group C's CONFLICT).** The table
   1:7F52 + 0x26 points at 1:7F3A = `8E 52 43 97 00 91 BE 35`; the PATS task queues 0x26 at
   0:48E5 and 0:4939. 0x28 is CDAN4's number for its own query; in RUTH 0x28 is 1:7F42, the mode
   0x08 answer. ATAFF-v5r §2.1 and the ledger's `features.pats` text name the descriptor rightly
   and the number wrongly.
5. **P1260 and U1451 are alternatives, never both in one decision (FACT, corrects ATAFF-v5r
   §2.1).** 0:4862-48B8: an answer of 00 immobilises at once with P1260; 01 past the one-second
   timer immobilises with P1260; no answer (0x80) past the same timer immobilises with U1451.
   Runs 2-4 show all three.
6. **Route (d) runs (runs 1-5).** With the PATS module as a node on the modelled bus, the
   unmodified ROM authorises a valid key 0.5 s after power-up, starts and idles; cuts the fuel
   1.03-1.05 s after the engine runs above underspeed when the answer is 01 or missing; counts
   0x08F7 to 4 over four such starts and gives no injector pulse on the fifth; and immobilises
   0.56 s after key-on on the answer 00.

## Runs

All on the engine plant through the session; nothing poked, no input held, the image as it is.
`emulator/tests/ruth_pats.rs` holds runs 2-6 as tests.

| Run | What | Result |
|---|---|---|
| 1 | `probes/r3b-run1-pats-cycles.txt`: load with blank keep-alive, a valid start, then six key cycles with no transponder | The probe passes on the first bus-manager pass (R62 bit 5 set by 0.1 s, one chip reset); first query at 2,788,777 states (0.465 s), answer 7F, verdict frame `41 93 81 7F` 44 ms later; about one query a second while running. With answer 01: about four queries a second, counter 1, 2, 3, 4, fuel cut each time, no pulses in cycles 5 and 6 |
| 2 | valid key from blank keep-alive | immobilised with counter 4 within 0.3 s (the keep-alive loss path 0:47E8-4802), authorised (state 2, verdict 0x81, counter 0) by 0.5 s; starts, idles in 600-1300 rpm; neither record set; 10 or more queries answered; no send refused |
| 3 | no transponder (answer 01), four starts and a fifth | fuel cut 1.03, 1.03, 1.03, 1.05 s after running above underspeed; state 4, verdict 01, P1260 record 0x80A0, U1451 record at rest; counter 1 to 4; fifth: R60 bit 3 set from the boot, 0 injector pulses in 7 s of key-on with 3 s of cranking; P1260 record 0x8020 after key-off (stored bit kept). The valid key then authorises, clears the counter and starts |
| 4 | wrong key (answer 00) | state 4 and R60 bit 3 set 0.56 s after key-on, P1260, counter 1; 0 pulses in 3 s of cranking |
| 5 | silent module (the ledger's `none` removed in the test) | every query ends unanswered, 0x08F6 stays 0x80; fuel cut 1.03 s after running; U1451 record set, P1260 not |
| 6 | route (c) chosen by `set_pats_route switch`, reset | host patches laid, export unchanged; state 1, R60 bit 3 clear, idles; route (b) refused (no data); back to `module`: no patches |

## 2. Register access and the probe

- **Helper 0:5A1D (FACT).** In: R3A the register byte, R3B the value. Bit 7 of R3A set: `stw
  R3A,[0x0F00]`, so R3A goes to 0x0F00 and R3B to 0x0F01. Clear: under DI, `stb R3A,[0x0F00]`, one
  `nop`, `ldb R3B,[0x0F01]`, EI. Callers: the handler (0:31E4, 320D, 3245, 32BF, 32CD), the PATS
  callback (0:35C1, 35F3), the probe (0:4973-49D3, ten calls), 0:4AC5, the transmit builder
  (0:4D9A, 4E46).
- **Direct accesses (FACT).** `stb [0x0F00]` of 0xFC and 0xFA in the handler (0:31EF, 321A, 32C5,
  32D3); the transmit builder's address byte (0:4DA0) and data bytes to 0x0F01 (0:4DAE-4E2A);
  `ldw [0x0F02]` in the receive poll (0:4E54, 4E6D); `stb [0x0F1F]` of 0xAA and 0x00 around a call
  through the RAM pointer 0x137A (0:4A72/4A7D, 0:5A84/5A8F); `ldb [0x0F30]` in the tick (0:234C,
  ATAFF-v5r §1.6).
- **The probe 0:496F (FACT).** Write 0x42 = 0x80; read 0x54, return unless 02; write 0x50 = 0x10,
  read it back, return unless 0x10; write 0x10 = 0x6A, 0x11 = 0x93, 0x51 = 0x12, 0x52 = 0x12,
  0x47 = 0xFF, 0x41 = 0xF9, 0x42 = 0x72; set R62 bit 5; under DI write the interrupt mask byte
  0x08 = 06 (priorities 17 and 18). The bus manager 0:49E0 (task, 8:25C0) calls it on every pass
  while R62 bit 5 is clear, so "the probe at boot" is its first pass. The handler calls it on a
  fault (0:3202) and the manager on a transmit timeout (R78 bit 2, 0:49FD-4A06).
- **Transmit timeout (FACT).** While Rc7 bit 3 (a frame is out) the tick counts 0x138A and at 2
  sets R78 bit 2 (0:24F9-250C; the count's period was not read). The handler clears both
  (0:3225-3228). A chip that never interrupts therefore gets reset again and again, and the queue
  head 0x1391 never moves: nothing more is sent until a reset.

## 3. The priority-17 handler (0:31C7-32ED; vector 8:2032 -> 8:20C7)

FACT, in order:

1. R62 bit 5 clear: return.
2. Read 0x45. Not zero: write byte 0xFC to 0x0F00. If bit 7 or bit 1 is set (and, for bit 7, R78
   bit 1 is not already set): set R78 bit 1, call the probe, go to 7.
3. Clear R78 bit 1. Read 0x44; bits 7-3 all clear: go to 7. Else write byte 0xFA to 0x0F00. Bit 4
   or bit 3 set: the fault path of step 2.
4. Clear Rc7 bit 3 and 0x138A. Queue head 0x1391 = 0xFF (nothing out): go to 7.
5. Bit 7 set: take the message number at 0x0400 + head, its descriptor from 1:7F52 + number, and
   if the high nibble of descriptor byte 1 is not zero and the byte at that offset has bit 7 set,
   call the address in the next two bytes (the callback). Bit 7 clear (so bit 5 or 6): write
   0x42 = 0x72.
6. Mark the queue slot 0x40, step the head by 2 (wrap at 0x0414); if the next slot's flag has
   bit 7, send it (0:4D68), else head = 0xFF. Then the code-list continuation 0:5884 when Rc7
   bits 1 and 0 ask for it.
7. Read 0x45, write 0xFC; read 0x44, write 0xFA; return.

The queue: ten slots of (number, flag) at 0x0400-0x0413, tail 0x1392, head 0x1391; 0:5A37 adds
(flag 0x80) and sends at once when nothing is out; the boot fills the slots with 0x4000 and the
head with 0xFF (8:2342-2356). It does not dedupe.

## 4. Frames

- **The transmit builder 0:4D68 (FACT).** Descriptor = word at 1:7F52 + number. Byte 0 goes to
  0x0F00 as it is. Byte 1: low nibble = header bytes in the descriptor, high nibble = offset of
  the callback entry. Byte 2 on: the header bytes, each to 0x0F01. If the first header byte's low
  nibble is 4, the byte 0x1393 (the sender of the last request) is written after it. If it is 3,
  register 0x42 is written first with the retry code: 0x72, then 0x52, then 0x32 on successive
  sends (0x1389, 0:4D7C-4D9A). Then one data item (a count and a pointer, 0:4DD2-4E40), bytes to
  0x0F01. Last, `ldb R3A,0xC0; call 5A1D`: register 0x40 is written (with whatever R3B holds), and
  Rc7 bit 3 is set.
- **The descriptors (FACT).** 22 entries, numbers 0x00-0x2A; in every one byte 0 = `0x80 | (16 -
  n)`, n the bytes written (2 for `8E`, 4 for `8C`, 9 for `87`). Two header forms: `41 xx`
  (xx = 6B or 93) and `C4`, the sender, then data. Only 0x26 has header nibble 3 and a callback.

  | Number | Descriptor | Frame as written |
  |---|---|---|
  | 0x24 | 1:7F33 `8C 02 41 93 21 F5 08` | `41 93`, 0x08F5 (verdict), 0x08F6 (answer) |
  | 0x26 | 1:7F3A `8E 52 43 97 00 91 BE 35` | `43 97`; callback 0:35BE |
  | others | 1:7EB6-7F4A | `41 6B` ... and `C4` sender ...: the diagnostic answers (group C, r3-obd-selftest.md) |

- **The wire (INFERENCE).** The headers fit SAE J1850's one-byte form: 0x41 a functional
  broadcast, 0xC4 node to node, 0x43 a **function read**, whose in-frame response is data from one
  node. Ford's CDAN2 book calls function 0x97 ANTI_THEFT_STATUS and 0x93 ENGINE_PAT_STATUS
  (pats.md §3.2). J1850's header has the sender third, which no descriptor writes, so the chip
  inserts its node address and the CRC. Not in the corpus; nothing in the ROM decides it.
- **The receive poll 0:4E4E (FACT; task, 8:25BB and 8:25C6, behind R62 bit 5).** Reads the word
  0x0F02: low byte status, high byte data. Bit 5 clear: nothing waiting. A byte with bit 7 set and
  bit 6 clear starts a frame at 0x04DC; a byte with bit 6 set and bit 7 clear ends it; the first
  byte times 4 indexes the handler table 1:7F7E (three entries: 0:5037, 0:4EBE, 0:584F). 0:584F
  queues the verdict message 0x24 when the third byte is 0xC1. INFERENCE: the first byte is the
  match index (0 the node address, 1 and 2 the functional addresses of registers 0x10 and 0x11),
  the second the sender. Group C reads the handlers.

## 5. PATS above the bus (FACT unless marked)

- **Callback 0:35BE.** Reads register 0x00. If it is 00, 01 or 7F: stores it to 0x08F6, sets R59
  bit 0, clears 0x08AA bit 4. Always: clears the retry code 0x1389 and count 0x1394 and writes
  0x42 = 0x72.
- **Task 0:47D3 (8:F0B0).** State 0x08F4, answer 0x08F6, verdict 0x08F5, T = 0x16BE (cleared
  each pass while underspeed, R5F bit 2), t0 = 0x16C8 (from 1:3706 = 45 at boot; both count
  1/1024 s, ATAFF-v5r §2.1).
  - Authorise (0:4859: clear R60 bit 3 and 0x08F7, verdict 0x81, send 0x24): answer 7F in state
    0, or in state 3 with T < 0x400 (to state 2); state 2 with the link latch 0x08AA bit 4 set, or
    state 1 with it clear (to state 1 or 2).
  - Answer 00 in state 0 or 3: immobilise now (0:48A4: set R60 bit 3, state 4, verdict 01, send
    0x24) with record 0x0A78.
  - Answer 01 or 0x80 in state 0: state 3 once t0 > 1:36F8 = 500. In state 3 with T >= 0x400:
    immobilise, with 0x0A7A if the answer is 0x80, else 0x0A78.
  - In state 0 or 3 with t0 >= 500, the query 0x26 is queued every pass (0:48CE-48E8).
  - In state 1 or 2 the query is polled (first after byte timer 0x1751 reaches 1:2068 = 8); a
    send that no callback follows is repeated while the retry code steps 0x72, 0x52, 0x32; at the
    third, record 0x0A7A and the link latch (0:48EB-4959). The latch moves state 2 to 1, which
    never immobilises.
- **Records.** 8:7A23 sets a record's bits 7 and 5 of the low byte and 0x80 in the high byte; run
  3: 0x2800 at rest, 0x80A0 when set, 0x8020 after key-off. Codes: 1:79DA + (0x0A78 - 0x0900) =
  1:7B52 = 0x1260 (P1260); 1:7B54 = 0xD451 (U1451).
- **Boot 8:2381-23AC and the lock-out.** Answer 0x80, state 0; R60 bit 3 set, then cleared and
  0x08F7 counted up if 0x08F7 < 4. So four boots may fuel; the fifth leaves the flag set and the
  fuel gate 0:3AE5-3AF1 cuts every event (run 3). A keep-alive loss (R58 bit 7) sets the flag and
  the counter to 4 until an answer of 7F (run 2).
- **Keep-alive range.** 0x0800-0x0AFF is INFERENCE (ATAFF-v5r §2.1). Run 3 fits it: the counter
  and the stored bit carry over key-off. Now `[profile] kam` with the `key_cycle` capability.

## 6. The register map

"Model" is what `emulator/src/scp.rs` does. Chip meanings are INFERENCE unless marked.

| Where | The code does (FACT) | Chip-side meaning | Model |
|---|---|---|---|
| 0x0F00 | byte: register number, bit 7 for a write; bytes 0xFA, 0xFC alone after reading 0x44, 0x45 | address port; 0xFA / 0xFC acknowledge the two status registers | as traced; reads 0x00 (UNKNOWN, never read) |
| 0x0F01 | read after a select; written once or many times after a write select | data port, auto-increment on write | as traced; no increment on read (UNKNOWN) |
| 0x0F02 / 0x0F03 | word read; status bits 5, 7, 6; data | receive queue: entry, first, last | queue filled by `receive` / `receive_wire`; empty reads 0 |
| 0x0F1F | 0xAA before, 0x00 after a call through RAM pointer 0x137A | UNKNOWN (a guard around downloaded code?) | not the chip's: dropped as before |
| reg 0x00 | read in the PATS callback | first in-frame response byte | the answering node's byte |
| reg 0x00-0x0F | written, ending at 0x0F | transmit buffer, right-justified | as traced |
| reg 0x10, 0x11 | 0x6A, 0x93 once | functional addresses accepted | kept; `receive_wire` matches 0x10-0x3E |
| reg 0x3F | 0x00 while R58 bit 7 (0:4AC2) | UNKNOWN | kept |
| reg 0x40 | written last in every send | send the buffer | sends; one frame at a time |
| reg 0x41, 0x47, 0x51, 0x52 | 0xF9, 0xFF, 0x12, 0x12 once | UNKNOWN (configuration; 0x47 an interrupt enable?) | kept, no effect |
| reg 0x42 | 0x80 first in the probe; 0x72 last; 0x72 / 0x52 / 0x32 before a retried send; 0x72 after a frame | control: bit 7 reset; the rest UNKNOWN (a retry count?) | bit 7 resets; else kept |
| reg 0x44 | bit 7 callback; bits 5, 6 close; bits 3, 4 fault | transmit status: answered; ended otherwise; faults | bit 7 answered, **bit 6 unanswered (PLACEHOLDER: 5 or 6, the ROM cannot tell)**; 3, 4 never |
| reg 0x45 | bits 7, 1 fault | error status | always 0 |
| reg 0x50 | 0x10 written and read back | node address (the PCM is 0x10 on SCP: general knowledge) | kept; logged as a frame's source |
| reg 0x54 | must read 02 | UNKNOWN: a device code or a ready state | reads 02 always |

Against group C's eleven requirements (r3-obd-selftest.md §9): rows 1-5 and 7-10 are met as
written (the transmit buffer, the queue with first/last bits, `match index, source, data` through
`receive_wire`, the retry and 0x3F writes accepted). **Differences:** row 6 asks for bit 7 on
every completed frame; the model gives bit 7 only to a frame a node answered in-frame and bit 6
otherwise, because the callback path needs the difference for U1451. RUTH closes both the same
way, so diagnostic answers flow either way (run 1: `41 93 81 7F` unanswered, the queue moves on).
Row 4's checksum is not modelled: frames are byte lists with no CRC. Row 11's tester is not
built: it would be a host that calls `receive_wire` and reads `Controller::log`.

## 7. The model

- **`emulator/src/scp.rs`**: `Controller` (the registers above, a frame in flight with its time
  on the bus, the receive queue, a log of the last 64 frames and counts) and `Node` (a name and
  `Answer`s: a header a frame starts with, and the in-frame reply; an empty reply is a silent
  node). A frame takes `2 + 8(n + 2) + 2 + 8(r + 1) + 3` bit times at the bus's bit rate
  (INFERENCE: J1850 PWM, 41.6 kbit/s; 7,932 states for the query at 6 MHz states). Then the
  status bit is set and the INT line raises the profile's interrupt source.
- **`bus65.rs`**: `Ext65::scp`, `None` by default. With it, the four ports in the companion
  window are the chip's; a module reset resets it. Without it nothing changed: the window is the
  silent stub, so every other image and the 8061 are untouched, and H4 (priority 17 stays masked)
  holds for them. H4 is lifted by configuration alone: with a controller the ROM's own probe
  passes and the ROM unmasks the source.
- **Ledger keys** (ledger-format.md §4.12, §4.18): `[machine.scp]` `controller = "ebc"`,
  `interrupt` (default 17), `bit_rate` (default 41600); `[profile.pats]` route `"module"` with
  `query`, `ok`, `wrong`, `none`, and optionally `switch`, `off`, `balance` for the delete tune.
- **Session**: `lay_pats_route` puts `PatsModule::node(transponder)` on the bus at load, reset
  and on `set_transponder`; `set_pats_route` chooses another route the profile has data for;
  `info.pats` gains `ledger_route` and `module` (queries, last answer, frames).
- **RUTH's ledger**: `[machine.scp]`; `[profile] kam` and `key_cycle`; `[profile.pats]` route
  `module`, query 43 97, ok 7F, wrong 00, none 01; six `[ram]` entries (state, verdict, answer,
  start counter, the two records).

## 8. Tests

`cargo test --release -p eec-emu --test ruth_pats`: 5 pass (runs 2-6). `scp.rs` unit tests: 6;
`tests/ledger_format.rs` covers the new keys. As run 2026-11-27: `cargo test --release -j 4 -p
eec-emu --no-fail-fast`, 62 suites, all pass after two expectations followed the ledger (RUTH now
lists `key_cycle`); the EEC-IV regression `eec_iv_images_match_the_pre_8065_baseline` passes
unchanged; `eec_v_pats` (NGIC9 route (c), CBR2 route (b)) and `ruth` pass; `eec-bench` passes;
`cargo clippy --release -p eec-emu -p eec-bench --all-targets -- -D warnings` is clean. The UI
crate (two glossary and tooltip edits for route `module`) was not built here.

## Still open

- **Which code a real PATS module sends for a wrong key and for no transponder, and when.** The
  ROM gives the three paths (00, 01, silence); the mapping in the ledger (`wrong` = 00, `none` =
  01) is INFERENCE and `none` is a PLACEHOLDER. A real module needs time to read a key and
  probably answers 01 before it decides; the node here answers the same from the first query, so
  a refused key never fires the engine (run 4), where a real one may start and stall. Confirm
  from a module's documentation or a bus log; the change is ledger data, or a node that changes
  its answer with time.
- **Register 0x44 bit 5 against bit 6**, registers 0x41, 0x47, 0x51, 0x52, 0x3F, the 0x42 codes,
  0x54's meaning, what 0x0F00 reads: UNKNOWN, bounded in section 6. The EBC functional
  specification would settle them.
- **Source insertion and the CRC** are INFERENCE; the bit rate is the standard's, not the
  corpus's.
- The transmit-timeout count's period (0:24F4-250C), and who queues message 0x28 (0:5A15 has no
  caller in the linear listings; a table pointer is likely): not read.
- The receive side is modelled but nothing drives it: a tester node and the OBD runs of
  r3-obd-selftest.md §8 are the next step on this model.
- ATAFF-v5r §2.1 and the ledger's `features.pats` text still say "0x28" and "U1451 ... and
  P1260"; this note corrects both, the older texts are not edited here.
- Adding `kam` gives RUTH brown-out and key-off behaviour it did not have (a module with no
  keep-alive range never powered off); the RUTH suites pass with it.
