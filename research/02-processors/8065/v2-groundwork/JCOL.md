# JCOL against CVAF1: which bytes differ, and which are code

V2-R item 1, 2026-11-25. Static byte compare and walks, with the tools in `tools/v2r-fam-a/`. Every claim is a row of [`JCOL.tsv`](./JCOL.tsv). Every `verified` value is `follow-up`. The VID block is given by address and length only. Its contents, which include a VIN, are not reproduced.

**Summary.**
1. JCOL is CVAF1 code with edits. Its vectors, masks, periods, tick loopback and HSO sites are CVAF1's, so every CVAF1 claim and oracle row holds for JCOL (JCOL-15).
2. Code edits are in banks 0, 8 and 9. Bank 1 differs only as calibration data (JCOL-14).
3. Three edits matter to V2:
   - 8:33b8 now writes the I/O pending register (bit 6, p22, which stays masked) (JCOL-06).
   - A new routine at 8:ff57 copies RAM into the 0x1F20-0x1F8D window on every main pass (JCOL-07, -08).
   - Two bank-9 bytes now decode as illegal opcodes on reachable task paths (JCOL-10).

## The differences

| Bank | Range | Bytes | Kind | What it is | Claims |
|---|---|---|---|---|---|
| 0 | 0:f5e8-f5f0 | 9 | code | flag test on byte 0x07C0 becomes a forced write of 0x6D and an unconditional `call fc46` | JCOL-04 |
| 0 | 0:fe00-fef1 (four runs) | | data, was 0xFF | table read by 8:ff57 | JCOL-03, -07 |
| 1 | 1:2004-1:93c7 | 4,137 against DNL0; 3,767 against BNQ0 | calibration | none in stubs, task lists, period or loopback tables, or walked bank-1 code. One Rf4-block word, 1:2742 = 0x0029 (0x0052), is read at 8:6b83 | JCOL-14 |
| 8 | 8:33ba | 1 | code operand | `orb R89,40` becomes `orb R9,40`, a write to I/O pending bit 6 | JCOL-05, -06 |
| 8 | 8:f80f-f811 | 3 | code | the last instruction of main-list task 8:f7cb becomes `call ff57` | JCOL-05, -08 |
| 8 | 8:ff57-ffff | 169 | new code, was 0xFF | data-logging copy into the 0x1F page | JCOL-07, -08 |
| 9 | 9:9514 | 1 | code | `0c` (shrdw) becomes `04`, an illegal opcode | JCOL-09, -10 |
| 9 | 9:97aa-97c4 | | code | `sjmp 97b7` plus 0xFF bytes, skipping a test | JCOL-09 |
| 9 | 9:982a | 1 | code | `jnc 9835` becomes `jnc 982d`, into an instruction, onto `e2` (illegal) | JCOL-09, -10 |
| 9 | 9:df5c-df5d | 2 | code | `sjmp dfc7` becomes `skip`, so 9:dfc7-e0cd is no longer reached | JCOL-09, -12 |
| 9 | 9:e5b9 | 1 | code | `jc` becomes `jgtu` | JCOL-09 |
| 9 | 9:ff05-9:fffd (six ranges) | 64 | VID | text, part and VIN fields (not reproduced) | JCOL-09 |

**Walk effect.** The JCOL walk has 52,674 instructions (CVAF1 52,710) (JCOL-12):
- bank 8 gains the 59 instructions of 8:ff57;
- bank 9 loses 98 instructions and gains 3;
- there are two new stops on illegal opcodes, at 9:9514 and 9:982d.

**Edits that look like errors (INFERENCE).** The 9:9514 and 9:982a edits each clear bit 3 of a byte and give invalid code. All the other edits decode as coherent instructions. A second dump of the module would settle it (JCOL-11).

## What V2 must expect on JCOL

- **Interrupts.** As CVAF1 (JCOL-15). In addition, count(22) = 0 must hold even after 8:33b8 sets I/O pending bit 6. A model that raises a masked pending bit must still not take it (JCOL-06).
- **Windows.** About 0x70 bytes are written to 0x1F20-0x1F8D on every main pass. V2g's window census and ROM-write log must list them (JCOL-08).
- **Long runs.** Two illegal-opcode sites sit in task 8:f9f9's tree. A 2M-instruction run may stop on one of them, depending on data the harness supplies (JCOL-10).

## Open points

**Decided by the ROM, trace still to finish:**
1. The data gates on the paths from task 8:f9f9 (word 1:a72c) to 9:9514 and 9:9829. Do they run under the idle harness?
2. The gate at 8:33b6 (`jgtu 33c4`) before the pending write.

**Outside the ROM:**
3. Whether the two bit-3 edits are in the module or only in this file (JCOL-11).

## Plan deltas

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| GW README §b "Common to all eight" | "Nothing ever writes a pending register except the boot clears" | Add the exception: JCOL 8:33b8 `orb R9,40` sets I/O pending bit 6 at run time. p22 stays masked | JCOL-06 |
| V2b (interrupt controller tests) | pending bits are set by sources and cleared at boot | Add a unit case: a byte write that sets a masked I/O pending bit is kept and never vectored (JCOL's p22) | JCOL-06 |
| V2g (ROM-write log, companion stubs) | the 0x1F00 page is the console page; 0x1F1C hook | JCOL writes 0x1F20-0x1F8D on every main pass (data logging). The stub must accept the writes and the log must count them | JCOL-07, -08 |
| V2h (8065 verdict over every banked image, V2.2) | every banked image passes over 2M instructions | JCOL may stop on an illegal opcode at 9:9514 or 9:982d, both from edits in the file. Either trace open point 1 and assert that JCOL does not reach them under the harness, or record JCOL's verdict as "illegal opcode from an image edit" with the address, rather than an emulator failure | JCOL-10, -11 |
| V3.1 (identity) | CVAF1 x3 share an id | JCOL must not take CVAF1's id: banks 0, 8 and 9 differ in code | JCOL-02 to -09 |
