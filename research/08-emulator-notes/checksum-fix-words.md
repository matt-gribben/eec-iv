# Checksum fix words, by strategy

The calibration editor saves an edited image with its checksum fixed only at a word the strategy's
ledger names in `[checksum] fix` (`emulator/docs/plans/constants-editor.md` §7.2, CE2, Q1). Each
word is traced in the ROM before it is named. The trace shows:

1. where the strategy's own checksum routine sums;
2. that the word is inside a summed range;
3. that no code reads the word for any other purpose.

Without a traced word, Save warns that the module's ROM check will fail on the file.

## GUFB (A9L), traced 2026-11-30

Image: `research/09-calibrations/GUFB/roms/A9L.bin` (sha256 `b65e5384…7b42e`). Tools:
`eec-bench` (`disassemble`, `xrefs`, `checksum`, `watch`, `track_reads`, `read_heat`, routines).

**FACT (disassembly, `disassemble` 0x7844):** `Do_Csum` at 0x7844 is called from 0x7821, in the
KOEO routine at 0x780D.
- It walks a table of `(start, end)` word pairs at 0x786A (`ldw R42,786a`).
- The table ends at a zero start word (`je 785f` at 0x7850).
- It adds each word with `ad2w R3c,[R3a++]` while `R3a <= end` (`jleu 7855`).
- At 0x785F it compares the sum with zero. If the sum is not zero it calls 0x7BAE with code
  0x15 (`scall 7bae` at 0x7864): code 15, ROM fail.

**FACT (bytes):** the table at 0x786A holds `2000, 9FFE, 0000`. That is one range, words
0x2000-0x9FFE, so bytes 0x2000-0x9FFF. The `checksum` command finds the same table (rule
`table`, sum 0x0000 on the stock image).

**FACT (the header):** 0x2004-0x200F is the header (region map), and it lies inside the range.

| Word | A9L | A9L2_220405 |
|---|---|---|
| 0x2004 | 0000 | 0000 |
| 0x2006 | DFFF | DFFF |
| 0x2008 | FF00 | FF00 |
| 0x200A | ECDE | 186B |
| 0x200C | A000 | A000 |
| 0x200E | 005D | 005D |

**FACT (static references, `xrefs` 0x2004 len 12):** no instruction reads 0x2004-0x200D. The
only reference to the header is at 0x84C2 (`ad3w R80,R6,[R0+200e]`), and it reads 0x200E.

**FACT (run-time reads, `track_reads` and `read_heat` 0x2000-0x2011):**
- **KOEO** (routine `koeo`, bench plant, codes pass): every header byte is read once. A
  watchpoint on 0x2004-0x200D (reads) stops first at 0x7855, inside `Do_Csum`.
- **Engine runs** (engine plant: routine `key-start`, 60 s running, routine `wot-pull`, routine
  `koer`): no read of 0x2000-0x2011 at all.

**FACT (calibrations compared):**
- A9L and A9L2_220405 (two calibrations of the strategy) differ in the header only at 0x200A.
- In every 32 KB image of the corpus surveyed, 0x200A-0x200B varies (DE, LA3, 8BAB, 8BAC), while
  0x200C-0x200F (`00 A0 5D 00`) is the same.

**INFERENCE:** 0x200A is the word Ford's tools set to balance each calibration's sum. It rests on
its varying alone between calibrations of one strategy. A Ford build listing naming it would
confirm it. The fix does not rest on this inference: what the save needs is a word the sum covers
and nothing else reads, and that is FACT above.

**Ledger:** `research/09-calibrations/GUFB/ledger.toml` `[checksum] fix = "0x200A"`, label FACT.

**Proof** (`emulator/tests/save_image.rs`):
1. A spark cell is edited, then saved with the fix.
2. The saved file is reloaded and KOEO is run on the bench. `Do_Csum` passes: the hyper burst is
   sent, and there is no code 15.
3. The same edit saved without the fix gives code 15 and no hyper burst.

**Q2 (does the word count toward the ids?):**
- **FACT (same test):** the strategy id of the fixed file is the stock image's, so the ledger
  still applies by key.
- The calibration id changes, as it does for any calibration edit.

## Other strategies

Not traced. Their ledgers have no `[checksum]` section, so Save warns.
- **RUTH:** the PATS profile's `balance` word is a candidate (Q1).
- **8065 strategies generally:** `fix_checksum` takes the word a user names.
