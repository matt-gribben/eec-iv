# Stored trouble codes in RAM: FTE1, NGIC9A5, CBR2 (V4-R item 6, for V4f)

Scope: where three EEC-V images keep their stored diagnostic trouble codes, how a RAM entry maps to a
code word, and the smallest ledger data that describes them and GUFB's EEC-IV bit field.
Every claim is labelled FACT (code bytes or a run), INFERENCE or UNKNOWN. Addresses are `bank:addr`.
Disassembly: `emulator/target/release/eec-dis <image> <bank:addr> <count>`. Runs: `eec-bench <image>`
with the JSON lines quoted, no plant, blank KAM unless stated. KAM ranges: `v2r-items.md` item 8
(none of the three ledgers has `[profile] kam` yet).

Summary (all FACT unless marked):

| Image | Code table | Entries | Record RAM | Record | Stored bit | KAM |
|---|---|---|---|---|---|---|
| FTE1 (CDAN4) | 1:5942, words | 184 (INFERENCE: end) | 0x0900-0x0A6F | 2 bytes | byte 0 bit 5 (0x20) | inside 0x075C-0x0BFF |
| NGIC9A5 | 1:80A8, words | 102 | 0x0490-0x055B | 2 bytes | byte 0 bit 1 (0x02) | inside 0x0400-0x05FF |
| CBR2 (RZAU1) | 1:8CD2, words | 225 | 0x0900-0x0AC1 | 2 bytes | byte 0 bit 5 (0x20) | inside 0x0770-0x0BFF |
| GUFB (EEC-IV) | 0x7143, bytes | 40 | 0x07C4-0x07C8 | 1 bit | the bit | 0x0700-0x07FF |

In all three EEC-V images record i (at base + 2 i) belongs to table word i (at table + 2 i): the code
subtracts the record base from the record address and adds the table address. A table word is the
code as OBD-II sends it: 0x0117 = P0117, 0x9602 = B1602, 0xD451 = U1451 (top two bits = P, C, B, U).

## 1. FTE1 (CDAN4-1ade4466)

**Table.** FACT: 1:5942, 16-bit words, first words `0112 0113 0117 0118 0125 1742`. The last words
before a block that is not codes are 1:5AAC = 1260, 1:5AAE = D451, 1:5AB0 = 1001; then
`0303 0201 8080 6E7E 6878` follows (the same bytes follow NGIC9A5's table at 1:8174). INFERENCE: 184
entries, 1:5942-1:5AB1, records 0x0900-0x0A6F.

**Index.** FACT: `sb3w R46,R2a,900; ad2w R46,5942; ldw R26,[R46]` at 8:70A0-8:70A9, and the same pair at
8:7884, 8:78E2, 8:7AF5 and 1:9892. R2a is the record address, so code = word at 1:5942 + (record - 0x0900).

**Setters.** FACT:
- 8:708D takes three inline bytes after the call: the record address (word) and an action byte, fetched
  by 8:94D2. `call 708d; 04 09 01` at 8:353C is record 0x0904 (P0117), action 1; 8:3558 is `06 09 01`
  (P0118). This corrects `fte1-engine-profile.md` line 105: the inline "04/06" are the low bytes of the
  record addresses 0x0904/0x0906, not table offsets.
- 8:7093 is the same routine with R2a and R2c loaded by the caller (17 call sites).
- The action byte picks a routine and a mask: 1-5 and 7 go through 8:7479 with a mask ORed into byte
  0x0851; 8 through 8:76D5 (mask 0x80); 9 through 8:758B (mask 0x10); 6 and 0x0A use byte 0x0852
  (8:7114-8:717D). Rdc = 0x0880 (8:2413) and the one-byte offsets are signed, so `[Rdc+d1]` = 0x0851.
- 8:7A7E (inline record address) confirms a code at once through 8:7A8D. PATS uses it (pats.md).
- Clear: 8:7AE3 (inline) / 8:7AEF (R2a); bulk clears 8:752B (0x0900-0x09B9) and 8:7959 (0x09BA-0x09C5).

**Record word.** FACT (8:7479-8:74D9, 8:7A8D-8:7AE2):
- byte 0 bits 0-3: a state number. 0 = no fault; 1 = failed in one powered cycle (pending); 3 after a
  second cycle fails (8:74A8-8:74C4); 2, 4, 5 on the ageing paths (8:77F0-8:7830).
- byte 0 bit 4 (0x10): set with the confirm (8:74C7). Meaning beyond that UNKNOWN.
- byte 0 bit 5 (0x20): **stored (confirmed)**. Set only in 8:7A8D (8:7ABD). While it is clear the
  routine counts the code into 0x0822 (records 0x0900-0x09DF, capped at 0x7F) or 0x081C.
- byte 0 bit 6 (0x40): failed in this powered cycle. Bit 7 (0x80): the test has reported.
- byte 1: 0x28 (40) after KAM is initialised; 8:7A8D writes 0x80 on confirm. INFERENCE: bits 0-6 are a
  count-down of cycles to erase (40 warm-ups, the OBD-II rule), bit 7 a "confirmed since" flag.
- Counters: 0x081C (codes with a state, any class), 0x0822 (stored codes in 0x0900-0x09DF), 0x081D
  (self-test mode, 8:7AC8). Freeze-frame code words 0x081E / 0x0820 (8:70B1-8:70BD).

**KAM.** FACT: 0x0900-0x0A6F is not in the boot clear lists; it lies in the uncleared span
0x075C-0x0BFF (`v2r-items.md` item 8, `fte1-engine-profile.md` line 35). INFERENCE: that span is KAM.

**Report path.** FACT: 1:9833-1:98DE walks record words from the cursor `[Re2+80]` to `[Re2+82]` and
writes up to three code words (high byte first) into a 6-byte buffer at 0x05F9 after one header byte.
The filter: with `R81.b6` or `Rc2.b6` a record is sent when byte 0 bit 5 is set (1:987E); with `R81.b4`
a record is sent when bit 5 is clear, its address is at most 0x09E0 and its state nibble is not 0
(1:9879-1:988D); with `Rc2.b5` it is sent when byte 1 bits 0-6 are 0 (1:9866, the self-test list).
INFERENCE: these are the stored-code, pending-code and on-demand requests (SCP modes 0x03, 0x07 and
the self-test). Three codes per message is the OBD-II mode 0x03 frame shape.

**Run.** FACT (eec-bench, FTE1.BIN):
- `set_ad 3=176, 8=<ECT>, 9=631; set_pip_rpm 1000; run 30 s; read 0x0900 len 0x170`. Records start
  as 0x2800. Every run shows 0x09F2 = 0x80A0 (P1000, stored at once) and 0x0934, 0x096C = 0x28C1
  (P0340, P1444, pending; no cam or other inputs on this bench).
  - ECT 631: nothing more. ECT 1023: **0x0906 = 0x28C1 (P0118)**. ECT 0: **0x0904 = 0x28C1 (P0117)**.
    ACT (ch 9) 1023: 0x0902 = 0x28C1 (P0113).
  - Without `set_pip_rpm` the ECT codes do not set in 60 s (gate 8:352C-8:353A: `R80.b1`, `R87.b1` or
    `Rbe.b0`, and timer `[Ree+35]` above 0x28).
- Second cycle: after the first 30 s, read 0x0600-0x0BFF and 0x1744-0x17FF, `reset`, `write_ram` them
  back, run 30 s again with ECT 1023: **0x0906 = 0x80F3** (state 3, bits 4-7, byte 1 = 0x80), as
  8:74A8-8:74D6 predicts. A third cycle leaves it there. 0x081C = 4 and 0x0822 = 0 after cycle one.

## 2. NGIC9A5 (NGIC9)

**Table.** FACT: 1:80A8-1:8173, 102 words. Entries 0-64 are `0107 0108 0112 0113 0117 0118 ... 1768`;
entries 65-101 start again at `0106 0111 ...` and end `1705`.

**Index.** FACT: 0:325C `sb3w R40,R26,492; ad2w R40,80a8` (R26 already stepped past the record), so
record base 0x0490 and code = word at 1:80A8 + (record - 0x0490). Records 0x0490-0x055B. The pats.md
records 0x0542/0x0544/0x0546 are entries 89-91 = 1:815A-1:815F (P1259, P1260, P1269): agrees.

**Setters.** FACT:
- 0:5321 (inline record address word) / 0:532F (R36 = record). Skipped while `[R6e+b0].b6` is set.
  - In self-test (`R98.b5` = 1): set byte 0 bit 0 and count in 0x048F.
  - Otherwise: set byte 0 bit 1, count in 0x048E, and zero byte 1.
- 0:5154-0:51C3 is a filtered setter by fault index R24: an up/down counter at `[0x06A8 + index]`
  against calibration limits `[Rfe + 0x104 + index]`, a "fault present" bit array at 0x0700 (bit =
  index; not KAM), then `record = 0x0490 + 2 * index` into 0:532F (0:51B7-0:51C1).
- Ageing 0:5386: for the first 0x41 (65) records byte 1 counts up (stops at 0xFF); the test at 0:5398
  (`cmpb R44,50; jnc`) calls 0:536D, which clears bit 1 and decrements 0x048E. Which side of 0x50
  clears is not run here (UNKNOWN; INFERENCE: a code not seen for 80 cycles is erased).
- Clears: 0:53AB zeroes 0xCE bytes from 0x048E (both counters and all 102 records); 0:53D0 clears bit 1
  of the first 65 and 0x048E; 0:53EE clears bit 0 of all 0x66 (102) and 0x048F.

**Record.** FACT: 2 bytes. Byte 0 bit 1 = **stored (continuous memory)**, bit 0 = on-demand self-test
result. Byte 1 = cycles since the code was last set. There is no pending state and no confirm step:
one detection stores the code. Only entries 0-64 can be stored codes (the ageing and clear loops, and
the report bounds below); entries 65-101 are self-test only.

**KAM.** FACT: 0x0490-0x055B is outside the boot clears (0x0600-0x0BFF, 0x0D00-0x0EFF, 0x1000-0x120C);
INFERENCE: KAM = 0x0400-0x05FF (`v2r-items.md` item 8).

**Report path.** FACT: 0:27F8 sets the walk 0x0490 to 0x0512 with first reply byte 0x53 and flag
`[R6e+b0].b4`; 0:2F2C sets 0x0490 to 0x055C with flag b5. The walker 0:321F-0:32A9 sends a record when
bit 1 is set (b4 request) or bit 0 is set (b5 request), three code words per message into 0x0D35.
INFERENCE: 0x53 is the positive reply to a "read stored codes" request 0x13.

**Run.** FACT (eec-bench, 12AF_NGIC9A5.256k.bin, `set_ad <ch>=<v>; run 20 s; read 0x0490 len 204`):
- Baseline (all A/D 512): 0x04B6, 0x04CC, 0x04D2, 0x04F6 = 0x0002 (P0327, P0532, P0562, P1358);
  0x048E = 4.
- ch 8 = 0: **0x0498 = 0x0002 (P0117)**; ch 8 = 1023: **0x049A = 0x0002 (P0118)**; 0x048E = 5.
- ch 9: P0112 / P0113. ch 7: P0122 / P0123. ch 6: P0107 / P0108. ch 2: P1433 / P1434. ch 3: P1436 / P1437.
  The other channels add nothing in 20 s.

## 3. CBR2 (RZAU1)

**Tables.** FACT, all indexed by (record - 0x0900):
- 1:8CD2-1:8E93: 225 code words (`0420 0430 1464 ...`, PATS B-codes at entries 16-23, `0300`-`0308`
  last). Read at 0:F8C2, 0:FB24, 0:71FA, 0:E675, 0:E6BB, 0:E6FC.
- 1:8E94-1:9055: 225 pointers to a calibration byte per code (0:F898-0:F8A5): 0 = off, 1 = confirm at
  once (0:F8AD-0:F8B7 through 0:FA04), 2 = the two-cycle logic (0:F8C2). 3 appears in the clear and
  report paths (0:FAB4, 0:722A).
- 1:9056: one class byte per code (index / 2), the action number that FTE1 passes inline (0:F8CA-0:F8D2).

Records 0x0900-0x0AC1. The pats.md records 0x0920-0x092E are entries 16-23: agrees.

**Setters.** FACT: 0:F886 / 0:F88D (R2a = record), skipped while `Rb8.b4` is set; clear 0:FA6B / 0:FA7C
through 0:FB09 and 0:FA85. The confirm 0:FA04-0:FA6A is FTE1's 8:7A8D with direct addresses: it sets
byte 0 bit 5 and bit 7 and byte 1 = 0x80, and counts into 0x077A (two-cycle classes, capped 0x7F) or
0x0784. The clear 0:FA85 drops bit 5 and writes byte 1 = 0x28.

**Record word.** FACT: the FTE1 layout (state nibble, 0x10, **0x20 stored**, 0x40, 0x80; byte 1).
INFERENCE: RZASA and CDAN4 share one code-manager design; CBR2 moved the action and an enable byte
into calibration tables.

**KAM.** FACT: outside the boot clears; inside the uncleared span 0x0770-0x0BFF (`v2r-items.md` item 8,
RZASA row). INFERENCE: KAM.

**Report path.** FACT: 0:71C4 on, the same walker as FTE1's: cursor `[Re0+80]`/`[Re0+82]`, buffer 0x05FA,
three code words per message. A record whose enable byte is 0 is skipped. With `Rb6.b6` a record is
sent when byte 0 bit 5 is set (0:721B); the other branches send on the state nibble (0:7243) or, with
`Rb6.b5`, on byte 1 bits 0-6 = 0 (0:7211).

**Run.** FACT (eec-bench, CBR2.bin, no inputs set):
- 1 s: all records 0x0000. 20 s: all 0x2800 except 0x0926, 0x092A, 0x092C, 0x0938 = 0x80A0 (B1602,
  B1213, B1342, P1000: stored at once); 0x0784 = 4. 60 s: also 0x0A58 = 0x28C1 (P0606, pending);
  0x0784 = 5, 0x077A = 0.
- Second cycle (read 0x0694-0x0719 and 0x0770-0x0BFF after 60 s, `reset`, `write_ram` back, run 60 s):
  **0x0A58 = 0x80F3** (P0606 stored). A third cycle: the same.
- No sensor fault was made: `set_ad` on channels 0-15 at 0 and 1023, with and without
  `set_pip_rpm 1000`, changed no record in 20 s. INFERENCE: CBR2's analogue inputs come through the
  expander's converter, which the bench has no input for (`rom-evidence-v4r.md` section 5).
  `set_lsi echo` and `fixed:` leave the records at 0 (the image does not reach the KAM initialise).

## 4. Generic model

What the reader needs, per strategy (FACT for the four above):

1. A code table: an array of N code values (`scalar.<id>`, `width` byte or word, `count` N). Exists.
2. A stored-code RAM array of N entries in table order (`ram.<id>`, `addr`). Exists, as bytes.
3. How one entry says "stored". This is the only new data:
   - GUFB: entry = 1 bit; bit n of the 5 bytes = table entry n.
   - FTE1, CBR2: entry = 2 bytes; stored when `byte0 & 0x20`.
   - NGIC9A5: entry = 2 bytes; stored when `byte0 & 0x02`.
4. How a table value prints: GUFB's byte is the decimal code (81, 135); the EEC-V word is the OBD-II
   two-byte code (top two bits P/C/B/U, then four hex digits).

Proposed ledger data (smallest that covers all four):

```toml
[self_test]
code_table    = "scalar.code_table"      # as today
stored_codes  = "ram.stored_codes"       # as today; addr = first entry
stored_layout = { v = "records", entry_bytes = 2, stored_mask = 0x20 }   # FTE1, CBR2
#               { v = "records", entry_bytes = 2, stored_mask = 0x02 }   # NGIC9A5
#               { v = "bits" }                                           # GUFB; the default when absent
code_format   = { v = "obd2" }           # word table; absent or "decimal" = GUFB's byte table
```

- `records`: entry i is `entry_bytes` bytes at `addr + i * entry_bytes`; code i is stored when
  (first byte & `stored_mask`) != 0. The entry count is the code table's `count`; `ram.stored_codes`
  then needs `count = N * entry_bytes` bytes (or the reader takes N from the table).
- Optional, not needed for V4.4: `pending_mask = 0x0F` (FTE1, CBR2: state nibble non-zero and the
  stored bit clear), `self_test_mask = 0x01` (NGIC9A5), `stored_count = N` where only the first N
  entries can be stored (NGIC9A5: 65).
- No "list of code words" layout is needed: none of the three keeps a FIFO of stored code words. The
  only code words in RAM are FTE1's and CBR2's freeze-frame words (0x081E/0x0820, 0x0786/0x0788).
- A table entry of 0 (GUFB) or a record whose code is disabled by calibration (CBR2 enable byte 0) can
  never show stored, so the reader needs no extra data for them.
- V4.4 expectations from the runs above: NGIC9A5 ch 8 = 1023 for 20 s gives P0118 stored in one cycle.
  FTE1 ECT 1023 with PIP gives P0118 pending in cycle one and stored only in cycle two (needs
  `[profile] kam` and a key cycle, or the test asserts pending plus P1000 stored). CBR2 from blank KAM
  gives B1602, B1213, B1342 and P1000 stored with no input.

## 5. Open

- FTE1 table end (184 entries) and the top record 0x0A6F: INFERENCE from the bytes after the table; the
  bound the report request loads into `[Re2+82]` is not traced.
- Which diagnostic request sets each report flag (FTE1 `R81.b6/b4`, `Rc2.b5/b6`; CBR2 `Rb6.b5/b6`;
  NGIC `[R6e+b0].b4/b5`): UNKNOWN; "mode 0x03 / 0x07 / self-test" is INFERENCE.
- FTE1/CBR2 byte 0 bit 4 and byte 1: partly decoded (ageing loop 8:779C-8:7846 not walked end to end).
- NGIC9A5 ageing: which side of 0x50 erases a code.
- CBR2 sensor fault by input: needs an input for the expander's converter; the bench has none.
- Which records light the MIL (FTE1 bytes 0x0850-0x0852, CBR2 0x07B5 / 0x0752): not traced.
- GUFB bit order inside the 5 bytes (bit 0 of byte 0 = entry 0?) is not stated in its ledger.
- `[profile] kam` for the three ledgers: the ranges here are upper bounds (init-table presets are not
  subtracted, `v2r-items.md` item 8). The record arrays are preset to 0x2800 by code on blank KAM, so
  they are KAM that the strategy initialises itself.
- Other CDAN4 members (LJC1), other NGIC9 members and MPON: not checked; INFERENCE that they share
  the layout of their family's image here.
