# FTE1 keep-alive memory: battery connect and loss

**Scope.** How FTE1 (catch CDAN4-1ade4466, `research/09-calibrations/CDAN4-1ade4466/roms/FTE1.BIN`) decides
that its keep-alive memory (KAM) is lost or damaged, what each test initialises, the order at boot, and what the
emulator must hold in RAM at the first power-up. Addresses are `bank:addr`. Labels FACT / INFERENCE / UNKNOWN.

**Tools.** The prebuilt `emulator/target/release/eec-dis` (point listings and a linear sweep of both banks) and
`eec-bench`. No source, ledger or test file was changed and nothing was built.

**Limit of the runs.** The prebuilt `eec-bench` (built 00:53) is older than the working tree: it refuses the
current ledger (`power_on_ram` and the `odd` device-select code are unknown to it). The runs therefore use a
scratch copy of the ledger as of commit be8abc3 (the last one that binary accepts), and the first power-up
content is written with `write_ram` before the first instruction, which is what `[machine] power_on_ram` does at
load (`emulator/src/ledger.rs`, the loop over `power_on_ram` in the machine profile's apply). The KAM code paths
do not depend on the two newer keys. Re-run section 6 with a rebuilt bench and the real ledger to close this.

## Summary

1. FTE1 has **no hardware "keep-alive power was lost" input**. Loss is found in software, from RAM content
   alone, by four independent tests (section 1). FACT for the tests; the absence of a hardware flag is FACT for
   the boot path read (8:2000-8:217D reads no status bit that gates KAM) and INFERENCE for the chip (the only
   reset cause the 8065 reports is the watchdog bit, 0x1B bit 6, `emulator/docs/plans/eec-v.md` P5).
2. The main test is three signature bytes and one word range, checked on **every pass of the foreground loop**
   (1:9A13, slot 1 of the task table at 1:6426). On failure it sets Rba bit 4 for exactly one pass; about thirty
   routines test that bit and initialise their own cells; the next pass writes the signatures.
3. The adaptive fuel tables are **not** part of that fan-out. They have their own sum word (0x083A) and are
   filled only when the sum disagrees (8:643B). The idle learned cells have a sum word too (0x0832, 1:B393).
   The code records are validated one by one at boot (8:804C).
4. All-zero RAM fails the signature test, so the reset pass runs and presets everything it covers. Zero is
   degenerate for one test only: the fuel sum (0 = 0). That leaves cells of 0, below the learning floor 0x40.
5. A whole-span 0xFF (or 0xA5) fill is the wrong model: the reset pass and the boot validation do not clear
   bits 0-4 of the records 0x09E0-0x0A6F, the high nibbles of the 6-byte blocks at 0x0A70, or about 400 other
   bytes. The ROM leaves whatever was there.
6. **Recommendation: no code change and no new mechanism.** Keep `[machine] power_on_ram =
   ["0x0B00..0x0BAB 0xFF"]`, drop the INTERIM wording, and cite this note. Zero elsewhere. After that
   power-up: 183 of 184 records read 0x2800, P1000 (0x09F2) reads 0x80A0, both tables are 0x80 with sum
   0x5600, the idle cells are 0 (section 6).

## 1. The tests (FACT, code)

Base registers (8:2401-8:2437): Rdc = 0x0880, Rde = 0x0980, Re0 = 0x0A80, Rd8 = 0x0480, Rea = 0x1480,
Ree = 0x1680. One-byte offsets are signed. Rfc = 0x4450 (run).

| # | Test | Where | Passes when | On failure |
|---|---|---|---|---|
| A | Signatures and one word | 1:9A32-1:9A55 | 0x0800 = AA, 0x0ABE = C6, 0x0BB2 = 75, and word 0x0840 within [1:488C] = 0x3333 .. [1:488E] = 0x4CCD | 1:9A57: Rba bit 4 set, 0x0BB2 = 0, the direct writes of section 2, then the fan-out of section 3 |
| B | Fuel table sum | 8:643B-8:645E (sum 8:645F) | sum of 0x0B00-0x0BAB differs from word 0x083A by at most 1 | both tables filled with 0x80 (8:64AF, 8:64C2), 0x083A = 0x5600, 0x085B = 0 |
| C | Idle learned sum | 1:B393-1:B3B0 | sum of the four words 0x082A-0x0830 differs from word 0x0832 by at most 1 | 1:B3B3: the eight bytes at 0x082A set to 0. Also reset on Rba bit 4 or a cell outside -0x666..+0x666 (1:B1A8-1:B1B7) |
| D | Record validation | 8:804C-8:81B5, table 1:5B2C (ten record groups) | per record: byte 1 bit 7 equals byte 0 bit 5; byte 1 bits 0-6 at most 0x28; for 0x0900-0x09DF also state nibble at most 5 and the state fits the group's action number | 0x0900-0x09DF: record = 0x2800 (8:8185-8:818B). 0x09E0-0x0A6F: only bit 5 cleared and byte 1 = 0x28 (8:8092 -> 8:7AE7, 8:7B3D, 8:7B68). The counters 0x081C and 0x0822 are recounted; if anything changed, 8:73FF runs (P1000 set) |

Other writers of the same state (FACT, code):

- **Forced reset by request.** 1:9702-1:970B writes 0 to the signature 0x0800 when R44 = 0x8010 and R9b bit 7
  is set, so test A fails on the next pass. Which diagnostic request this is: UNKNOWN.
- **Code clear.** Byte 0x1486 (`[Rea+6]`) not zero runs the same diagnostic initialisers as Rba bit 4
  (8:6DD3-8:6E05) and several of the learned-value resets (8:9007, 8:A2D1, 1:E59A, 8:6DAE).
- Rba bit 4 has one setter (1:9A57) and one clearer (1:9A20) in the linear sweep of both banks.

**No hardware flag.** FACT: from the reset vector to the loop (8:2000 -> 8:24B3 -> 8:20B8 -> 8:2100-8:217D) the
code clears RAM, loads the init table 1:5C04, runs the converter and calls the routines of section 4. It reads
0x0A bit 7 (converter busy) and nothing else that selects a KAM path. The init table writes pages 00-04 and
10-17 only, so nothing in 0x0600-0x0BFF is preset by it. Test A reads RAM only. INFERENCE: the module has no
keep-alive-lost bit for the strategy to read; a strategy that had one would not need three signature bytes.

## 2. What the reset writes itself (1:9A57-1:9AC1, FACT)

Rba bit 4 = 1; 0x0BB2 = 0; Rc1 bit 6 = 1; idle cells 0x082A-0x0831 = 0 (call 1:B3B3); 0x0856-0x0859 = 0;
0x08DE = 0x08E0 = 0x0100 and 0x08DA = 0x08DC = 0x8000 (values from the run; the same four are written by
8:9010-8:9024); 0x0855 = 0xD8; 0x083C = 0x083E = 0; 0x0842 and 0x12B3 = [1:448B]; 0x1283 = 0;
**0x0840 = 0x4000**; Ra6 bit 5 = 0; 0x0838 = 0x0839 = 0. It does not write 0x083A or 0x0B00-0x0BAB.

On the next pass (1:9A1D-1:9A30) Rba bit 4 is cleared and 0x0800 = AA, 0x0ABE = C6, 0x0BB2 = 75 are written.

## 3. The fan-out: every test of Rba bit 4 (FACT, code; meanings INFERENCE unless a note is cited)

| Site | What it initialises |
|---|---|
| 8:6DEA-8:6E05 (diagnostics, task slot 0x84 via 8:6C0E) | 0x1485 = 0; 8:7259: records 0x0900-0x09DF lose state, bit 4 and bit 6 (8:752B, 8:7959, 8:75F3 and 8:7766 with inline ranges 0x09D8-0x09DF / blocks 0x0A70 and 0x09C6-0x09D7 / blocks 0x0A88), mask bytes 0x0850-0x0852; 8:7D4E: freeze frame 0x0802-0x0812; 8:73FF: 0x0850 OR 0x6D, 0x0814-0x0819 = 0, P1000 confirmed (8:7A7E, record 0x09F2); **8:7C00: every record 0x0900-0x0A6F byte 0 AND 0x5F, byte 1 = 0x28**, 0x081C = 0x0822 = 0; 8:7DB9: 0x081A = 0; 8:7EA9: 0x039C-0x03A0, and 0x0BAC-0x0BB0 = 0 |
| 8:612D (fuel, slot 0x34) | calls test B again; nothing unconditional |
| 1:B1A8 (idle air) | idle learned cells = 0 (fte1-idle-air-v4r.md) |
| 1:BF66, 1:BFB8 | 0x0834 / 0x0836 (DPFE learned zero, fte1-extra-inputs-v4r.md) = the present reading |
| 8:4DF6, 8:4E4C | R8e bit 2; word 0x0854 |
| 8:5819, 1:A291 | 0x0828 = 0; the learned word at 0x0824 + index = 0 |
| 8:39C5 | R8b, 0x04FC, 0x04FE from [Rf0+2]; word 0x08D4 |
| 8:8379 | 0x0858 bit 5 = 0; 0x08A0-0x08A7 from calibration (Rfe + 0x14C) |
| 8:9007 | 0x08DA-0x08E1 as section 2 |
| 8:A2D1 | 0x085C = 0x0600, 0x085E-0x0865 = 0x8000, 0x086A = 0 (not reached in the reset pass of the runs: these bytes kept their fill) |
| 8:F105, 8:F121 | 0x08EC, 0x08D0, 0x08D2 from R7a / R79 |
| 1:9D8D | 0x084E = R7a, 0x084F = R79 |
| 1:F841 | 0x087A, 0x087C from [Rf4+36], [Rf4+38] |
| 1:85A6, 1:89D4, 1:B90E | 0x08E2 = 0; 0x0856 bits 5 and 4 = 0; 0x1142 = 0 |
| 1:E5EF, 1:E59A | calls 1:DD1D, 1:EC92, 1:D80B, 1:E7A8, 1:E9E9; 0x0713 / 0x0737 bit 2 = 0 (oxygen sensor and catalyst monitors: INFERENCE) |
| 8:F7C0, 8:F9F4, 8:FA3B | 0x048E-0x0495 = 0, 0x1684 / 0x1685 = 0, records cleared through 8:7C70 (inline) |
| 1:8A0A, 8:BB84, 8:6DAE | a call to 1:9923 with 0xBF; a skip; Rbc bit 7 |

**What no test clears (FACT, run with the span filled FF and with A5, 20 s, section 6).** These bytes kept the
fill: 0x075C-0x07FF, 0x0801, 0x0813, 0x0823, 0x0829, 0x0843, 0x0853, 0x085A, 0x085C-0x086B, 0x089F,
0x08A8-0x08C5, 0x08C8-0x08C9, 0x08E3, 0x08E5-0x08FF, 0x0ABF-0x0AFF, 0x0BB1, 0x0BB3, 0x0BB8-0x0BFF; bits 0-4 of
byte 0 of the 72 records 0x09E0-0x0A6F; the high nibble of byte 0 of the thirteen 6-byte blocks 0x0A70-0x0ABD;
bits of 0x0850 and 0x0852. Some are read by code (0x08BC-0x08C9 at 8:2877-8:2B13, 0x085A at 1:651D,
0x0BB4-0x0BB8 at 1:A5E8-1:A659); the sweep finds no direct reference to 0x075C-0x07FF or 0x0ABF-0x0AFF.

**The upper records.** FACT: the pending report takes a record only when its address is at most 0x09DE and its
state nibble is not 0 (1:9884-1:988D); the stored report takes bit 5 (1:987E). So bits 0-4 of a record in
0x09E0-0x0A6F are never reported by the ROM, and neither the reset (mask 0x5F at 8:7C19) nor the validation
clears them. With the FF fill bit 5 is set in one record only (P1000), as with zero.

## 4. Order at power-up (FACT, code and run)

| Step | Where | t (run) |
|---|---|---|
| Clear 0x34-0x174, 0x0176-0x05FF, 0x1000-0x1743, 0x0700-0x0713, 0x071E-0x0737, 0x0742-0x075B; init table | 8:20B8-8:211B | 0 |
| Calibration pointers, base registers | 8:214A (8:FE53), 8:214D (8:2401) | |
| **Test B** (fuel sum) | 8:2152 | 10 ms |
| **Test C** (idle sum) | 8:2155 -> 1:B393 | |
| **Test D** (records) | 8:215C | |
| 0x0838 / 0x0839 complement pair -> Rc2 bit 0 | 8:215F (8:A9BC), 8:2162-8:217D | |
| Records: bits 6 and 7 cleared for the new powered cycle | 8:2239 -> 8:7C26 | |
| Loop pass 1: **test A** fails, Rba bit 4 set | 1:9A13 | 19 ms |
| Rest of pass 1: the fan-out (records preset at 8:7C00) | section 3 | 51-56 ms |
| Loop pass 2: signatures written, Rba bit 4 cleared | 1:9A1D | 58 ms |

Tests B, C and D run once, before test A has ever run, and B runs again in pass 1. None of them is forced by
test A: a failed signature with a consistent fuel sum keeps the tables (run, section 6).

## 5. What a real battery connect is, and what the emulator should hold

- UNKNOWN: what the module's keep-alive RAM holds when the battery is first connected. It is whatever the RAM
  chip powers up with. Nothing in the image tells.
- FACT: the strategy needs no particular content. Any content fails test A unless the three bytes and the word
  happen to be right, and any content fails test B unless the 172 bytes happen to sum to the word at 0x083A.
- FACT: all-zero RAM is one of the few contents that passes test B, and the cells it leaves (0) are below the
  learning floor (1:2667 = 0x40, fte1-fuel-v4r.md section 3). Test C also passes on zero, with no effect:
  its reset value is zero.
- FACT: every other cell is either preset by the reset pass or left as found. For the cells left as found,
  zero is the content without residue: no state in the upper records, no bits in the 0x0A70 blocks or in
  0x0850 / 0x0852. FF and A5 leave residue the ROM never removes (section 3).

So the first power-up content that the ROM treats as lost KAM everywhere, with nothing left over, is: **zero,
except that the fuel tables must not sum to the word at 0x083A**. `0x0B00..0x0BAB 0xFF` does that (sum 0xAB54
against 0): test B fills all 172 bytes at 10 ms, so none of the FF survives.

**Recommended change (generic, ledger only).**

- Keep `[machine] power_on_ram = { v = ["0x0B00..0x0BAB 0xFF"], ... }` in the CDAN4 ledger. Replace the
  INTERIM sentence in its `src` with: tests A-D of this note; zero fails the signature test (1:9A32) so the
  reset pass presets the rest; the fuel tables are the one range with its own sum test (8:643B), which zero
  passes. Label stays INFERENCE: the ROM side is FACT, the real RAM content at battery connect is UNKNOWN.
- Do not fill 0x075C-0x0BFF. Do not add a hardware flag, a reset-cause bit or a bus feature: FTE1 reads none.
- No emulator source change. `power_on_ram` is already generic (ranges and a byte from the ledger).

Not needed for this, noted for the stored-code reader: the ROM's own pending list stops at record 0x09DE
(1:9884). A reader that shows a state nibble as pending for records above that shows more than the module
reports. With the recommended content the nibbles are 0, so it does not arise.

## 6. Runs (eec-bench, FTE1.BIN, scratch ledger as stated above)

Stepped boot, 500 instructions a step, no plant (`run instructions`, `read`):

| Content | Event | Instr. | t |
|---|---|---|---|
| zero | Rba = 0x10, then 0x0840 = 0x4000 | 16,000 | 19.1 ms |
| zero | 0x0900 = 0x2800, 0x09E0 = 0x2800, 0x09F2 = 0x80A0 | 39,500-43,000 | 51-56 ms |
| zero | Rba = 0, 0x0800 = AA, 0x0ABE = C6, 0x0BB2 = 75; **0x083A = 0, 0x0B00 = 00** | 44,500 | 58.2 ms |
| tables FF | **0x083A = 0x5600, 0x0B00 = 80** (boot, test B) | 8,500 | 10.2 ms |
| tables FF | Rba = 0x10 | 16,500 | 19.9 ms |
| tables FF | records as above; signatures written, Rba = 0 | 40,000-45,000 | 52-59 ms |

After 20 s, no plant (`read 0x0600 len 0x600`):

| Content at power-up | Records not 0x2800 | Records with bit 5 | Fuel tables | 0x083A | Idle cells / 0x0832 | 0x0A70 blocks | 0x0850-0x0852 |
|---|---|---|---|---|---|---|---|
| zero | 0x09F2 = 0x80A0 | 1 | all 00 | 0x0000 | 0 / 0 | 00 | 61 00 00 |
| **0x0B00-0x0BAB = FF** | 0x09F2 = 0x80A0 | 1 | **all 80** | **0x5600** | 0 / 0 | 00 | 61 00 00 |
| 0x075C-0x0BFF = FF | 72: 0x09E0-0x0A6F = 0x281F, 0x09F2 = 0x80BF | 1 | all 80 | 0x5600 | 0 / 0 | F0 | 73 00 FC |
| 0x075C-0x0BFF = A5 | 72: 0x2805, 0x09F2 = 0x80A5 | 1 | all 80 | 0x5600 | 0 / 0 | A0 | 61 00 A4 |

The recommended content and zero differ after 20 s in 0x083A-0x083B and 0x0B00-0x0BAB only. Signatures AA / C6 /
75 and 0x0840 = 0x4000 in all four.

Engine plant, 2000 rpm hold, 15 % throttle, lever P, 90 °C, 60 s: zero gives tables 0x00-0x15 (learning up from
the floor it should never be under), sum 0x0036, 0x0844 / 0x0846 = 0x0092 / 0x0093; the recommended content gives
tables 0x4B-0x80, sum 0x557C, 0x0844 / 0x0846 = 0x00D0. Records in both: only 0x09F2 = 0x80A0. Idle cells 0.
(The trim values belong to the older scratch ledger's plant, not to this note.)

Second power-up (20 s from the recommended content, the span 0x075C-0x0BFF read out, cell 0x0B10 set to 0x90
and 0x083A raised by 0x10 as a learned state, then written back before the first instruction of a new machine;
Rba read after 30,000 instructions, the rest after 5 s):

| Change before the second power-up | Rba | 0x0B10 | 0x083A | Result |
|---|---|---|---|---|
| none | 00 | 90 | 0x5610 | KAM kept, no reset |
| 0x083A raised by 2 more | 00 | 80 | 0x5600 | test B alone: tables refilled, no reset pass |
| 0x0800 = 0 | 10 | 90 | 0x5610 | test A: reset pass, signatures rewritten, **tables kept** |
| 0x0ABE = 0 | 10 | 90 | 0x5610 | the same |
| 0x0840 = 0xFFFF | 10 | 90 | 0x5610 | the same; 0x0840 back to 0x4000 |

## 7. Open

- Real RAM content at battery connect: UNKNOWN (a bench module would tell: read 0x0600-0x0BFF after a battery
  connect and one key-on).
- The cells no test clears (section 3): each one's meaning, and whether zero is the value a module's own
  learning starts from, is not traced. The ones with read sites are 0x0829, 0x085A, 0x089E-0x089F,
  0x08BC-0x08C9, 0x0BB4-0x0BB8.
- 8:A2D1 (0x085C-0x086B) tests Rba bit 4 but was not reached in the reset pass; its gate is not traced.
- Word 0x0840 (valid 0x3333-0x4CCD, reset 0x4000; written at 8:E8D0) and the request at 1:9702: meaning UNKNOWN.
- `[profile] kam` for FTE1: the span 0x075C-0x0BFF is still an upper bound. Tests A-D and the fan-out place
  0x0800-0x0BB2 inside it (FACT for the cells named here); 0x075C-0x07FF has no direct reference in the sweep.
- Re-run section 6 on a bench built from the working tree with the real ledger key.
- LJC1 (the other CDAN4 member): not checked.
