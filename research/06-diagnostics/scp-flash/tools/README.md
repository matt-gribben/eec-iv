# flashscan

**Status:** 2026-11-21. Research tool. It answers [`../../scp-flash-and-debug.md`](../../scp-flash-and-debug.md) §6-A: does an EEC-V strategy image hold a flash erase/program routine?

A static scanner for EEC-V (8065) images, built on the emulator's `decode_8065` and its banked `Bus` (`peek65`).

## What it does

1. **Walk.** A recursive-descent walk from reset (0x2000) and the interrupt vectors (0x2010-0x205F) in every bank. It follows calls, branches and ROMBANK prefixes, and finds jump tables (runs of two or more word pointers into code that decodes cleanly). Coverage: about 78-83 % of bytes on the 112 KB images (banks 1, 8), 73-77 % on 256 KB (banks 0, 1, 8, 9), and about 18 % on the NGIC9 set.
2. **Checks on reached code.** Register constants are tracked locally and cleared at labels, calls and bank switches:
   - A. stores whose address resolves into 0x2000-0xFFFF (the program/flash window);
   - B. stores into 0x0400-0x1FFF (external RAM/IO), as a histogram;
   - C. flash-command-like constants (0x20, 0x40, 0x80, 0xAA, 0x55, 0xA0, 0xD0 and others) stored through a pointer;
   - D. copy loops (an indexed load and an indexed store inside a short backward branch);
   - E. `push <reg>; ret` indirect transfers, and direct transfers below 0x2000;
   - K. writes to SFR 0x11 (bank select);
   - L. `ldw #0x0400-0x1FFF` used as a store destination (a RAM buffer pointer).
3. **Raw sweeps at every byte offset, reached or not:**
   - F. `st`/`stb [R0+abs]` with abs at or above 0x2000;
   - G. ROMBANK-prefixed stores;
   - H. `push; ret`;
   - I. 16-bit call/jump below 0x2000;
   - J. `ldw` of the AMD/Intel unlock addresses (5555, 2AAA, AAAA and others).

## Use

```
cargo build --release
target/release/flashscan [-v] [--no-tables] <image.bin> ...
# every public EEC-V image:
for g in ../../../09-calibrations/*/group.toml; do find "$(dirname "$g")/roms" -iname '*.bin' -print0; done | xargs -0 target/release/flashscan
```

`-v` lists every hit, not just those in reached code. `--no-tables` turns off jump-table discovery.

## Result (all 39 public EEC-V images)

[`summary.txt`](./summary.txt) has the per-image counts from that run. It was made before section L existed, so L is missing. The full listing (1.4 MB) is not kept: rerun the scanner to get it.

- **No flash erase/program routine was found** (INFERENCE, static).
  - The only stores that resolve into 0x2000-0xFFFF are in bank 8 at about FE7A/FE83. That code complements, writes, compares and restores through R46 = E002, which is a RAM-presence probe.
  - The `ldw #AAAA / #5555` hit (bank 8, about 9414) is a RAM march test followed by a checksum. AAAA and 5555 are data values written to a walking address there, not command addresses.
  - The C hits are single stores that the surrounding code explains, with no command, erase and poll sequence.
- **The SCP command dispatch table was found** in bank 1 at about 5E12: 3-byte entries for SCP function bytes 03, 13, 14, 22, 23, 25, 27, 2A, 2C, 30-37, 3F and B1, with handlers from 8F41 up. None of its handlers writes flash.
- On the 256 KB CBR2/MPON images, about 700 "stores at or above 0x2000" land on 0xF000-0xF5FF. That is a data block reached through the data bank, not the program bank.
- **Limits:**
  - Code the walk never reached could still hide a routine. The raw sweeps cover every byte, but only for the patterns listed above.
  - Constant tracking is local, so a pointer computed elsewhere is missed by A.
  - NGIC9 coverage is low.
  - The conclusion fits the CDAN2 "SBDS Flash procedure" being supplied by the tool, outside the strategy image.
