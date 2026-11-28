# RUTH (ATAFF): OBD-II and the self-test run on the bus-controller model (RUTH full build R3, group E)

Runs, then code, 2026-11-27, branch `claude/busy-gauss-4n3rk0` (worktree branch
`worktree-agent-a1cced9084577c5a0`, base 018ab4d). Labels: **FACT** = code bytes at the address
given, or a run; **INFERENCE** = reasoned, with what would confirm it; **UNKNOWN** = hardware the
code cannot show, or a path not read (said which). Addresses are `bank:addr`; image
`research/09-calibrations/ATAFF/roms/RUTH.bin`; calibration is bank 1.

This note repeats the eleven runs `r3-obd-selftest.md` section 8 (group C) listed, on the model
of `r3-ebc-pats.md` (group B), through a tester node on the bus. It settles what the receive
path decides of group B's open register points and corrects one calibration value of group C's
note. Listings: `tools/ruthdis.py`. Probe: `tools/probes/probe_r3e.rs` (copy to
`emulator/tests/`, run `cargo test --release --test probe_r3e -- --nocapture`); it drives the
session's commands only, and reads RAM and the program counter.

All runs: the engine plant, the session's own start, the worktree's ledger as it was at 018ab4d
(PATS route `module`; the diagnostic path does not ask the route: the gate is R62 bit 5 alone,
0:4E4F). Nothing writes the module's memory, no input is held, the image is as it is. A key
cycle is `key off`, three seconds, `key on` (the ledger's `kam` 0x0800-0x0AFF kept). The cam
fault is the sensor's connector pulled (`fault cam-open on`, or `engine cam_open`).

## Summary

- **The diagnostic path runs end to end (FACT, runs 1-11).** A request frame from a tester
  reaches RUTH's receive poll through the controller's queue, RUTH's own handlers answer, and
  every answer group C read from the code came back byte for byte: mode 0x01 PID 00 =
  `41 00 BF 9F B1 10`, PID 1C = 04, the code lists of modes 0x03, 0x07, 0x13, the clear by 0x04,
  the freeze frame by 0x02, the self-tests by 0x31 / 0x33, the output test by 0xB1.
- **The tester is generic.** `scp::Request` is a type byte, a target (a function or a node
  address), the tester's address and the data; the session's `scp_request` sends it and lists
  what the strategy sent back. No address, mode or message of RUTH is in production code.
- **What the receive path settles** (section 3): the queue gives `match index, sender, data`
  with no checksum and no target (FACT: mode 0x14 is accepted only at exactly three bytes,
  0:50DA-0:50E1, and the first byte indexes a three-entry table, 0:4E8D-0:4E97). It does not
  touch register 0x44: bit 5 against bit 6 stays UNKNOWN, and with a tester that acknowledges,
  RUTH's answers close with bit 7 (run evidence).
- **Correction to r3-obd-selftest.md section 3.2:** the tester session's limit 1:3708 is 0x30 =
  48 eighths, **6 s**, not 72 / 9 s (FACT: the byte; run 10: R78 bit 0 cleared 6.18 s after the
  last mode 0x3F).
- **Output-test state 0 is not answered** when the state already is 0 (FACT, 0:6BA6-0:6BB4 and
  run 9): the answer is sent on a change of 0x156B against 0x156A.

## 1. The tester node and the command

- **`emulator/src/scp.rs`.** `Controller::node_sends(wire)` queues a frame of another node (type,
  target, sender, data; no checksum). One frame is on the bus at a time: a waiting frame starts
  when the bus is free, lasts its bit times (group B's frame time, with one byte of in-frame
  acknowledgement when the chip's filters pass it), then meets `receive_wire`; a frame the
  strategy sends meanwhile goes out after it. `Controller::heard` keeps the last 16 with the
  match index and the count of the strategy's frames before each. `Node::listening(name,
  address, functions)` acknowledges in-frame, with its address, every physical frame to that
  address and every functional frame to one of the functions (INFERENCE: J1850 PWM's
  acknowledgement). `Controller::request(&Request)` puts the tester's node on the bus and sends;
  `Controller::exchange()` pairs the last request with the strategy's frames the tester
  acknowledged since. `scp::crc` is SAE J1850's checksum, for showing frames as a bus monitor
  would (`Sent::wire()`: header, the chip's node address, data, checksum).
- **Defaults** (SAE figures, not RUTH's; each can be given): tester address 0xF1 and type byte
  0x61 for a functional request (SAE J1979 on J1850 PWM), 0xC4 for a physical one (the type
  RUTH's own physical answers carry). The filter reads only bit 2 of the type byte
  (physical), as group B's model did.
- **Session** (`emulator/src/session/scp_link.rs`): `scp_request` (`functional` or `physical`
  target, `data`, optional `source`, `listen`, `type`, `wait_s` 0.5 s by default) sends, runs the
  machine and returns `request` (wire bytes, `delivered`, `match`, time) and `responses`
  (`after_ms`, wire bytes, data, the acknowledgement); `scp_frames` lists the bus. Both are in
  eec-bench's catalogue. Routine steps: `tester ADDR [listen FN ...]`, `scan functional|physical
  ADDR BYTE ...`, `expect scan BYTE ...`, `expect scan none` (through `RoutineHost`, so the UI's
  routines get them from the same session). Without `[machine.scp]` the command is refused.
- `time_s` of a frame is exact since the module last powered up; frames from before a key-off
  are early by the unpowered time (the chip's clock does not run then).

## 2. The runs

Request and answer bytes are as on the wire (INFERENCE for the third byte and the checksum,
section 3); `+ms` is from the request's end to the answer's send command. RAM is read after
each request's wait.

| Run | Request | Answer and evidence |
|---|---|---|
| 1 link | key on, 0.2 s | R62 = 0x21 (bit 5) at 0.2 s; 0:496F and 0:4982 executed once each, 0:4E54 twice; in the next 5 s 0:4E54 113 times (engine off) and the priority-17 handler 0:31CD 6 times |
| 2 mode 01 | `61 6A F1 01 00` at 5.2 s (engine off) | +13.6 ms `41 6B 10 41 00 BF 9F B1 10 79` |
| | `01 0C` engine off; idling | `41 0C 00 00`; `41 0C 0B 67` with word 0x0176 = 0x0B67 (730 rpm) |
| | `01 1C`; `01 05`; `01 10`; `01 01` | `41 1C 04`; `41 05 80` (88 °C); `41 10 01 AB`; `41 01 00 06 00 00` |
| | `01 0B` (not in 1:809F) | no answer in 0.5 s |
| 3 lists | cycle 1 after 60 s: `07` | +57.7 ms `47 15 18 04 43 13 09`: P1518, P0443, P1309 (records 0x28C1) |
| | cycle 1: `03` | no answer (0x0872 = 0) |
| | cycle 2 after 60 s: `03` | +47.3 ms `43 15 18 04 43 13 09`; records 0x80F3, 0x80F3, 0x80B2; 0x0872 = 3 |
| | cycle 2: `07`; `01 01` | no answer; `41 01 03 06 00 00` (0x1558 = 3) |
| 4 freeze frame | `02 02 00`; `02 00 00`; `02 0C 00` (cycle 1) | `42 02 00 13 09` (0x0852 = 0x1309); `42 00 00 7F 98 00 00`; `42 0C 00 0B 22` |
| 5 clear | `04` in cycle 2 | +58.3 ms `44`; 0.5 s later 0x0872 = 0, 0x086C = 2, 0x13B1 back to 0, records 0x0946 = 0x2841, 0x0974 = 0x28C1 (pending again), 0x09E4 and 0x0A06 at rest, 0x0852 = 0x1518 (a new freeze frame for the fault that came back) |
| | then `03`; `07`; `01 01`; `02 02 00` | no answer; `47 15 18 04 43 00 00`; `41 01 00 06 00 00`; `42 02 00 15 18` |
| 6 physical | `C4 10 F5 13` (cycle 2) | +13.6 ms `C4 F5 10 53 15 18 04 43 13 09`, +80.9 ms `C4 F5 10 53 02 31 00 00 00 00`: the three and P0231 |
| | `C4 10 F5 03` | `C4 F5 10 43 15 18 04 43 13 09` |
| | `C4 10 F5 99` (no such mode); `31 85` | `7F 99 00 00 00 11`; `7F 31 85 00 00 12` |
| | mode 0x14 | not sent in these runs (0x04 runs the same clear, 0x13B1 = 1; the handler 0:50D7 is FACT by the listing) |
| 7 engine off test | `31 81` 1 s after key-on | `7F 31 81 00 00 22` (0x138C = 0) |
| | `33 81` before a test | `7F 33 81 00 00 22` |
| | `31 81` at 14.2 s | +26.9 ms `7F 31 81 00 00 00`; 0.5 s later 0x13B0 = 0x0B, 0x1569 = 0x0A, R73 bit 7, R77 = 0x01, 0x138E = 0x81, R9B = 0 (lamp off); 1 s on 0x1569 = 0x14, R65 = 0xAA, R77 = 0x03, 0x138C = 2 |
| | `31 81` and `33 81` while it runs | both `... 22` |
| | end | 0x138C = 3, R67 bit 5, 0x13B0 = 0 at 14.2 s after the request; 0x086D = 4 |
| | `33 81` | +31.4 ms `73 15 18 06 03 02 31`, +76.3 ms `73 16 50 00 00 00 00`: P1518, P0603, P0231, P1650; 0x138C back to 1; a second `33 81` gets `... 22` |
| | `31 81` with the engine idling | `7F 31 81 00 00 22` |
| 8 engine running test | `31 82` idling warm, 61.7 s | +25.5 ms `7F 31 82 00 00 00`; 0.5 s later 0x13B0 = 0x0A, 0x1568 = 2, R76 = 0xB1, R73 bit 7, 0x138C = 2; 0x1568 = 3 after 24.6 s (1:6827 = 200 eighths) with word 0x037E risen from 0x0B6B to 0x17A7; results ready (0x138C = 3) 79.7 s after the request, 0x086D = 6 |
| | `33 82` | `73 15 18 04 43 02 31`, `73 16 50 17 03 14 08`: P1518, P0443, P0231, P1650, P1703, P1408; a second read `... 22` |
| 9 output test | `31 84` engine off | `7F 31 84 00 00 00`; 0x13B0 = 0x0C, R70 = 0x34, 0x138E = 0x84, 0x138C = 2 |
| | `B1 00 25 01` to `04` | `7F B1 00 25 01 00` ... `04 00`; R65 = 0xA8, 0x98, 0x68, 0x64 (1:836C); R9B 0x08 until state 2, 0x0C from state 3 |
| | `B1 00 25 05`; then `B1 00 25 00` | `7F B1 00 25 05 12`, R65 = 0; no answer |
| | `32 84` | `7F 32 84 00 00 61`; 0x13B0 = 0, 0x138C = 3; again: the same answer |
| 10 tester present | `C4 10 F5 3F` | +1.0 ms `7F 3F 00 00 00 00`; R78 bit 0 set, timer 0x1750 from 0xFF to 0 counting 8 a second; the bit clears 6.18 s after the request, with 0x1750 between 0x2C and 0x34 |
| 11 cam sensor | routine with `fault cam-open on`: cycle 1 `07`, `03` | `47 03 40 15 18 04 43` and `47 13 09 00 00 00 00`; no answer |
| | cycle 2 `03`; `07`; `01 01`; `02 02 00` | `43 03 40 15 18 04 43` and `43 13 09 ...`; no answer; `41 01 04 06 00 00`; `42 02 00 13 09`; record 0x0918 = 0x80F3, 0x0872 = 4 |

Notes on the runs:

- **Run 2** agrees with group C's run 5 for the PID map and PID 01, and with the plant for PID
  0C (the test asks within 60 rpm of the crankshaft). Answers come 1 to 64 ms after the request:
  the poll is a task, the answer goes out in the same pass.
- **Run 3 and 6:** a list is one frame per pass (0:5925): the second frame of mode 0x13 came
  67 ms after the first.
- **Run 5:** the faults whose cause is still there come back within the half second as failed
  in this key cycle. P1309 and P0231 did not come back in the 5 s watched.
- **Run 7:** the codes are real ones of this bench: P0603 because the load starts from blank
  keep-alive memory (R6F bit 0, 8:7C6D-8:7CB2: a battery that was disconnected); P1518, P0231
  and P1650 from inputs the plant does not give yet (`r2-io-monitors.md` "Plant inputs R4 must
  add"). The record 0x0A06 (P0231) was not in the probe's print, which leaves out records at
  0x2800 and 0x0000; the walk sent it, so its byte 1 bits 0-6 were 0 (`r3-obd-selftest.md`
  section 5.6) and it read 0x0000 (INFERENCE; print it to confirm). The duration fits the
  code: 4.5 s + 8.5 s of output states (1:6825 = 36, 1:6826 = 68 eighths) and the memory test.
- **Run 8:** the three checks that end the test at once did not fire (no P1705, P1501, P1101).
  P1703 and P1650 are, by Ford's published meaning (general knowledge, no document in the
  repository), the brake and the steering-pressure switch not operated during the test: nobody
  pressed the pedal or turned the wheel, which is what the run did. P1408 and P0443 are sub-tests
  on plant inputs not modelled. Which state of 0x1568 each code comes from was not followed
  (sampled at the end only); R5A bit 4 read 0 at the samples.
- **Run 9:** only R9B of the driver bytes was watched; bit 2 comes on with R65 = 0x68.

## 3. The settled register points

| Point (r3-ebc-pats.md) | Finding |
|---|---|
| Receive queue content | FACT: the first byte times 4 indexes the table 1:7F7E of three `flags, address` entries with no range check (0:4E8D-0:4E97), so the chip gives 0, 1 or 2 there; the second byte is kept as the answer's target (0x1393, 0:503B); the count 0x138B is index + sender + data, with no checksum: mode 0x14 needs exactly 3 (0:50DA-0:50E1) and the general response copies `count - 2` request bytes (0:58FB-0:5918). Runs: physical requests arrive under index 0, functional 0x6A under 1 |
| A frame must be whole in the queue | FACT: an empty read inside a frame leaves the poll with the partial frame dropped (0:4E72 to 0:4EBC); the model queues a frame at once. A byte with bits 7 and 6 both set is taken as a middle byte (0:4E75-0:4E7B); the model never gives one (UNKNOWN what the chip means by it) |
| Source byte on transmit | The request RUTH sees has the sender and no target; the answer RUTH writes has the target and no sender (all 22 descriptors). INFERENCE, stronger than before: the chip strips and inserts the pair symmetrically, so the wire has both. The model shows `header, register 0x50, data` in `Sent::wire()`; a bus capture confirms it |
| Checksum | FACT that RUTH neither writes nor reads one. On the wire: INFERENCE (J1850's CRC, shown by `scp::crc`); the model does not check it on receive |
| Register 0x44 bit 5 or 6 for an unacknowledged frame | **Not decided by the receive path**: the poll 0:4E4E reads only the word 0x0F02. Still PLACEHOLDER (bit 6). With an acknowledging tester the answers end with bit 7 and, having no callback nibble, run nothing more (0:3256-0:325D); 54 of 55 frames of run 9 were acknowledged |
| Register 0x41 = 0xF9, 0x47 = 0xFF | INFERENCE (new): interrupt enables for the status registers. The handler acts on bits 7-3 of 0x44 (mask 0xF8, 0:3210) and 0xF9 enables those and bit 0; 0x47 = 0xFF all of 0x45. Bits 1 and 2 of 0x44 left out would then be receive events, which RUTH polls instead. Confirm from the chip's specification |
| Receive raises no interrupt | Consistent with the runs: requests are served from the task poll alone, with the handler running only for transmit ends |

## 4. Tests

`emulator/tests/ruth_obd.rs` (5): mode 0x01 live data against RAM and the plant, and an unknown
PID unanswered; a scan tool reads P0340 pending in the first key cycle and stored after the key
cycle (modes 0x07, 0x03, PID 01, physical 0x13); mode 0x04 clears and the fault returns as
pending; the engine-off self-test is refused early, runs, and gives its on-demand codes by mode
0x33; a routine scans and checks. `scp.rs` unit tests: 13 (7 new: the checksum's check values,
request layout and refusals, bus time and the queue, the filter, acknowledgement and pairing,
one frame at a time, bounds). `routine.rs`: the new steps parse; a host with no bus fails them.
The checks wait for the record's state, and read a list only across a steady stored count
(other faults store in the same seconds).

## 5. Revised proposal for `[self_test]` and the ledger (for R4; nothing here is in the ledger)

Group C's proposal (`r3-obd-selftest.md` section 7) stands as written for `[self_test]`
(`code_table`, `stored_codes`, `stored_layout = "records"`, `stored_record_bytes = 2`,
`stored_mask = 32`, `code_format = "obd2"`), the `obd` capability and its `[ram]` and `[scalar]`
entries; each `src` can now add "r3-obd-runs.md run N" as its run on the bus. `kam` and
`key_cycle` are already in the ledger (group B). Changes and additions:

```toml
[scalar.tester_timeout]
name   = "Tester session limit"
addr   = "1:0x3708"
width  = "byte"
signed = false
scale  = 0.125
unit   = "s"
label  = "FACT"
src    = "r3-obd-runs.md run 10: 0x30 = 48 eighths; R78 bit 0 cleared 6.18 s after mode 0x3F (0:4A08-0:4A12). r3-obd-selftest.md section 3.2 says 72: corrected"

[ram.tester_present]
name  = "Tester session open"
addr  = "0x0078"
bit   = 0
label = "FACT"
src   = "r3-obd-runs.md run 10: set by mode 0x3F (0:572B), cleared by the limit (0:4A12)"

[ram.self_test_routine]
name  = "Self-test routine selected"
addr  = "0x138E"
width = "byte"
label = "FACT"
src   = "r3-obd-runs.md runs 7-9: 0x81, 0x82, 0x84 after mode 0x31 (0:5539)"

[ram.output_test_state]
name  = "Output test state commanded"
addr  = "0x156B"
width = "byte"
label = "FACT"
src   = "r3-obd-runs.md run 9: mode 0xB1 command 0x0025 (0:57BD); 1-4 load R65 from 1:836C"
```

The self-test itself has no ledger form today: `[self_test]` describes STI / STO pins and RUTH
has neither. A generic extension for R4 to design (a proposal, not built; the names are
suggestions), so a front end can offer "KOEO" for a strategy whose test starts on the link:

```toml
# [self_test.link]: a self-test started and read by diagnostic requests on a bus of [machine].
# bus      = "scp"
# node     = { v = 16, label = "FACT", src = "0:496F: register 0x50 = 0x10" }
# koeo     = { v = [49, 129], ... }   # the request that starts it: 31 81 (run 7)
# koer     = { v = [49, 130], ... }   # 31 82 (run 8)
# results  = { v = [51], ... }        # 33 and the routine number; codes follow byte 0x73, three a frame
# accepted = { v = [127, 49], ... }   # the answer's first bytes; its last byte 00 = started, 22 = refused
# status   = "ram.self_test_status"   # 2 running, 3 results ready (0:4A28)
```

Until then the session's `scp_request` and the routine steps run it with the bytes given.

## Still open

- Register 0x44 bit 5 against bit 6, the both-bits receive status, and the meaning of 0x41,
  0x47, 0x51, 0x52, 0x3F and the 0x42 codes: the chip's specification. A diagnostic answer sent
  with no node acknowledging was not run on RUTH (group B's run 1 shows the PATS status frame
  closing that way).
- The wire form (sender third, the checksum) and the tester's address: a bus capture.
- Mode 0x14 over the bus, mode 0x06, 0x08, 0x22, 0x23, the security modes 0x27 and 0x30, the
  data packets 0x2A / 0x2C and the download modes were not run.
- The engine-running test's sub-states against its codes (run 8), the driver bytes R9C-R9F in
  the output test, and what each R65 bit switches (ROM-decidable, as group C listed).
- P1518, P0443, P1309, P0231, P1650, P1408: plant inputs for R4; after them a clean engine-off
  test should answer `73 00 00 00 00 00` and the tests here can ask for exactly one code.
- The tester stays on the bus until a load; there is no command to unplug it. `scp_frames`
  times before a key-off lack the unpowered time.
- The UI has no panel for the tester; its routines reach it through the session.
- These runs used the worktree ledger's PATS route `module`; with route `switch` as the default
  the same requests apply (not rerun here).
