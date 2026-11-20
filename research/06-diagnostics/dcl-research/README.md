# DCL/CART scan of the public images (2026-11-20)

This scan asks which of the 113 public EEC-IV images contain code for the CART, the serial port on the 81C62/81C65 companion chip that carries DCL ([technical-notes.md §14](../technical-notes.md), [tables.md §13-16](../tables.md)). It answers [open-questions.md](../open-questions.md) §8 "which production catch codes implement DCL" for the images we have.

Short answer: **63 of the 113 EEC-IV images (29 of 53 strategies) contain DCL/CART code; 49 (23 strategies) contain none; 1 (P3M, an 8065 image in the EEC-IV rows) is unclear.** A9L and the other early 8061 strategies have none. 57 images carry a 2400-baud UART handler that checks for the Echo Module ID and Go CART command bytes used by babroval and doncreat0r and then switches the CART to 9600 or 19200 baud. In 56 of them a synthetic host run gets the 0x01 reply and the baud switch; the 57th, DZA1, is set by its calibration to start in CART mode. The other 6 (DC/LUX0) have CART code that their calibrations switch off.

## Files

| File | What it is |
|---|---|
| `scan.tsv` | One row per EEC-IV catalog image (113), sorted by strategy key |
| `accesses.tsv` | One row per image x window address x PC x read/write (static and dynamic merged) |
| `scan-8065.tsv`, `accesses-8065.tsv` | The same for the 39 `eec-v` catalog rows, run on the 8065 core (dynamic only) |
| `tools/` | The `dclscan` crate: `src/lib.rs` plus one binary per tool (`scan`, `listing`, `probe`, `rawscan`, `carthost`, `cmdtable`, `hexdump`). It depends on `emulator/` by path; nothing under `emulator/` was changed |
| `cart-register-map.md` | What the code does with each CART register, the DCL frame and command layout, and a synthetic CART-mode host run |
| `runs/` | Output of `carthost` (X1L, ZA0, DC) and `cmdtable` |

Strategy ids are identity scheme 3 keys (`v3-...`). `scan` computes each key with `identity::identify_with` and asserts it equals the key for that path in `emulator/tests/data/identity-golden.tsv`. EEC-V rows have no golden key and are grouped by their catalog folder (`8065:CDAN4`, ...).

Reproduce (about one minute on a 16-core machine; two runs gave byte-identical files):

```
cd research/06-diagnostics/dcl-research/tools
CARGO_TARGET_DIR=<scratch>/target cargo build --release
<scratch>/target/release/scan eec-iv 8 30 8     # writes scan.tsv, accesses.tsv
<scratch>/target/release/scan eec-v 8 0 0       # writes scan-8065.tsv, accesses-8065.tsv
<scratch>/target/release/listing X1L 4059 4200  # reached code, window operands marked; add `raw` for a linear decode
<scratch>/target/release/probe DC/DC.BIN 21be 3 Rf4+2
<scratch>/target/release/rawscan                # byte search that does not use the code walk
```

## Windows and the register map

All FACT, from the Ford Hardware Reference (HWREF, `research/10-sources/EEC-IV_Custom_IC_Architecture.pdf`, a gitignored local file; see `10-sources/LARGE-FILES.md`):

- **Where the CART sits.** The 81C62 RAM/CART and 81C65 RAM/CART/DUCE are made in address mask options. The CART registers are at `nn00-nn1D`, `nn20-nn2B` and `nn3A-nn3D`, with nn = 09 for option A, 12 for option C and 0F for option D (§16-3.2.1, Tables 14-1 and 15-1). Option A puts RAM at 0100-08FF, option C at 0A00-11FF, and the 81C65 option D at 0400-0BFF.
- **Register map, HWREF Table 16-2 (PDF page 354):**

| Offset | Read | Write |
|---|---|---|
| nn00-nn1D | Information Word registers IW0-IWE (low byte even, high byte odd) | same |
| nn20/21 | Transmit Control Register | same |
| nn22/23 | Transmit Verify Error Status | - |
| nn24/25 | Receive Error Status | - |
| nn26 | Slot Count Register | - |
| nn27 | Frame Length Register | same |
| nn28 | CART Status Register (CSR) | - |
| nn29 | - | CART Control Register (CCR) |
| nn2A | - | Test Mode Control (supplier testing only) |
| nn3A-3D | Test status (supplier testing only) | Test Node |

- **CCR bits (Figure 16-5, Table 16-3, PDF pages 355-356):** bits 0-1 baud (00 = 2400, 01 = 4800, 10 = 9600, 11 = 19200); bit 3 = 1 UART mode, 0 CART mode; bit 4 interrupt enable; bit 5 test-mode request; bit 6 pause; bit 7 software reset.
- **UART mode (§16-4.2, Table 16-8, PDF pages 376-379):** the UART transmit buffer is nn01 (the high byte of IW0) and the receive buffer is nn03 (the high byte of IW1). CSR bit 0 = receive buffer full, bit 1 = transmit buffer empty, bit 2 echoes the UART mode bit, bit 5 = receive overrun. With interrupts on, the CART raises its INT output on receive-full or transmit-empty (CART mode: at the start of each frame).
- **Other window addresses:** nn1F Execute Enable Register; 092F off-chip port (81C61/81C62 only); 0930-0939 EPROM ROM ports; 0940-097F DUCE/HLOS on the 81C65/81C66 (Table 17-2). Table 2-4 (option A memory map) gives 0C00-0FFF to the calibration console: 0C80-0CFF its status register (read only), 0D00 the console-present register, 0F00-0FFF "Spare Port".

The scan covers 0900-09FF, 0C00-0CFF, 0F00-0FFF and, added because Table 16-2 puts the option C CART there, 1200-12FF.

## Method

Per image, `scan` does:

1. **Static.** Every instruction the identity walk reached (`identity::code_map`) is decoded. It records the A operand when it is `[R0+d16]` with d16 in a window (`abs`), `[Rn+d16]` with d16 in a window (`idx`, base n != 0), or a word immediate in a window (`imm`). After `ldw Rn,#window` or `ad3w Rn,R0,#window` it follows the straight-line code (through jumps and calls, up to 48 instructions, until Rn is overwritten) and records uses of Rn as a base (`ptr`). For a store it also looks for an immediate load of the stored register just before it with no branch landing in between (`static_value`). For each of the 8 interrupt vectors it lists the reached code reachable from the handler (`static_isr`).
2. **Dynamic.** Four runs from reset, single-stepping the CPU in the tool. Before each step it decodes the instruction, computes the A operand's effective address from the current registers and, if it is in a window, logs address, PC, read/write, size and value (reads before the step, writes after it), and whether the PC was inside an interrupt handler (`dyn_ctx`).
   - `idle`: 8 s, all HSI pins high.
   - `hsi3`: 30 s with HSI3 low. On A9L this is STI grounded (`harness.rs` `a9l_pins::STI_GROUNDED`); for other strategies it is only "HSI3 low".
   - `ext`: 8 s with the external interrupt (vector 0x2018) pended every 20 ms.
   - `host`: 8 s with a synthetic DCL host (`Uart::dcl_handshake`). It delivers the Echo Module ID bytes `00 00 00 00 00 01 82 00 00 00 83` at 2000-2050 ms, then 100 ms of nothing, then Go CART `00 00 00 00 00 01 04 00 00 00 05` at 2155-2205 ms, one byte every 5 ms. For each byte it puts the byte in 0903, sets 0928 to 0x05 (receive full, UART mode) and pends the external interrupt. After the last byte it pends the interrupt every 20 ms. Writes to 0901 and to the CCR that change the value are logged with their time.
   - Cross-check: every window byte that changed during a run must have a logged write. No image has an unlogged change.
3. **Sweeps.** A (PC, read/write) pair that touches more than 8 window addresses in the runs is a sweep (RAM clear, RAM test or table copy). Sweeps are kept in `accesses.tsv` (column `sweep`; dropped for 8065 images) but do not count as hits.

`scan.tsv` columns: `static_hits` (abs/idx/ptr rows), `static_imm`, `dyn_hits` and `dyn_accesses` (idle and HSI3 runs, sweeps excluded), `addresses` (all non-sweep, non-immediate addresses), `cart_regs`, `ccr_writes` (every CCR value seen in any run, or found as a constant), `mask_option` (pages whose peripheral registers are used), `ram_pages` (0x01xx-0x1Fxx pages any data access touched in the runs), `isr`, `first_pcs`, `imm_constants`, `instructions` per run, `ext_forced/taken`, `ccr_init_idle` (CCR written by the strategy's own start-up in the idle run), `handshake` (host-run writes that change the CCR or the transmit buffer, as `time-ms:register@pc=value`, then [interrupts forced/taken]), `class`, `reason`. `accesses.tsv` columns are named in its header; `n_idle`, `n_hsi3`, `n_ext` and `n_host` are access counts per run.

## Classification rule

For each CART page (09, 0F, 12), a **CCR write** is a store to nn29 or a word store to nn28. INFERENCE: a word store at even address nn28 puts its high byte on nn29, the CCR. This rests on Ford text about byte lanes and the 8-bit MBus, not only on the emulator's bus model ([cart-register-map.md](cart-register-map.md) §4). 57 of the 63 "yes" images rely on this; they store the same value in both bytes (see Surprises). Counted accesses are static `abs`/`idx`/`ptr` hits and idle/HSI3 run accesses, never immediates or sweeps.

- **yes**: the image writes the CCR on a page, and on the same page it also touches another CART register (nn00-nn1D, nn20-nn27, nn2A-nn2B, nn3A-nn3D) or reads the CSR.
- **unclear**: it writes the CCR or the Execute Enable Register (nn1F) on a page and touches the CART range there, but the rule above fails; or it only has word constants in nn20-nn2B.
- **no**: otherwise. CART-range hits on a page where the image writes neither nn1F nor the CCR do not count; for that image the page is RAM or console space. This is what puts A9L2_220405 in "no".

The forced-interrupt and synthetic-host runs do not take part in the rule; they only confirm and describe it.

## Results

### Counts

| Class | Images | Strategies |
|---|---|---|
| yes | 63 | 29 |
| no | 49 | 23 |
| unclear | 1 | 1 (P3M, an 8065 image) |

### By strategy

"Design" comes from the `host` run (UART handshake) or from the code (DC/LUX0, CZAJL). DUCE = the image writes 0940-096E.

| Strategy key | Images | Catalog folders | Class | Design | DUCE | 092F / 0930 |
|---|---|---|---|---|---|---|
| `v3-55916edcdf4a3345` | 9 | CBAZA, KID2/T4M02 | yes | UART 2400 handshake, then CART 9600 (CCR 0x92) | yes | 0930 |
| `v3-0435285a9faae0be` | 1 | CBAZ0/HUG2 | yes | same, 9600 | yes | 0930 |
| `v3-a8fe93d3d6716fab` | 1 | CBAZ0/P5X0 | yes | same, 9600 | yes | 0930 |
| `v3-2ae6734fa0f25481` | 2 | AHACA | yes | same, 9600 | yes | 0930 |
| `v3-89c72f58c763c89a` | 1 | AHACA/AKC0 | yes | same, 9600 | yes | 0930 |
| `v3-c5684ca947e5b3b6` | 3 | AHACB, VEX1 | yes | same, 9600 | yes | 0930 |
| `v3-39262206ff495d80` | 1 | GHAJ0/ANTI | yes | same, 9600 | yes | 0930 |
| `v3-50a1cbf89b0f2180` | 1 | VET1 | yes | same, 9600 | yes | 0930 |
| `v3-8c36ca25459ce942` | 1 | CZAW0/W4D2 | yes | same, 9600 | yes | 0930 |
| `v3-e708e5b1cf7b8d36` | 1 | CZAW0/T4J1 | yes | same, 9600 | yes | 0930 |
| `v3-b6cca376fa4a1c2e` | 1 | BIGBERTHA | yes | same, 9600 | yes | 0930 |
| `v3-ca4773389794ee78` | 1 | CZAJL/DZA1 | yes | CART 2400 from start-up (CCR 0x90; calibration byte 0x03); Go CART value 0x92 in code | yes | 0930 |
| `v3-11d333f802d69ea9` | 7 | GSALI, KID2/GSALI_* | yes | UART 2400 handshake, then CART 19200 (CCR 0x93) | - | both |
| `v3-9ea98c2db532ca13` | 2 | GSALC | yes | same, 19200 | - | both |
| `v3-58665f2f230dd1ef` | 8 | ANY1 | yes | same, 19200 | - | both |
| `v3-b5616035f5355688` | 2 | C1A1 | yes | same, 19200 | - | both |
| `v3-cac645bb8152953a` | 3 | LHBL0 | yes | same, 19200 | - | both |
| `v3-9b7813e54acc8c1d` | 1 | LHBL0/C3P1 | yes | same, 19200 | - | both |
| `v3-720e24152db9fbc4` | 1 | LHBL1/P2Y0 | yes | same, 19200 | - | both |
| `v3-d9f7c296a88b958c` | 2 | LHBL2/ALT0, KID2/LHBL0 | yes | same, 19200 | - | both |
| `v3-d94354c3d014a7d4` | 1 | ELK1/U2L1 | yes | same, 19200 | - | both |
| `v3-3d849aa6486cfac6` | 2 | KID2/BAN1, KID2/diff/KID2 | yes | same, 19200 | - | both |
| `v3-46736244e581e1d4` | 1 | KID2/A1C | yes | same, 19200 | - | both |
| `v3-6c2c1f41dfb491a4` | 1 | KID2/JOY0 | yes | same, 19200 | - | both |
| `v3-75ea42562a29174f` | 1 | KID2/SUB2 | yes | same, 19200 | - | both |
| `v3-b35a69675b64be0f` | 1 | openeec-X1L | yes | same, 19200 | - | both |
| `v3-ec0c42cf39c51f50` | 1 | openeec-M0M2 | yes | same, 19200 | - | both |
| `v3-3f861e08d444d8b5` | 3 | DC/DC, DC/DE, LUX0/DE | yes | CART 2400 (CCR 0x10), start-up skipped by calibration | - | both |
| `v3-ee58d488cb77e8e7` | 3 | LUX0/DA1, LUX0/DB1, KID2/DA1 | yes | same as DC | - | both |
| `v3-f2952ea2fa7fa1cd` | 1 | KID2/P3M (8065) | unclear | CCR 0x98 at 0F29 from start-up; nothing else reached | yes (0F) | - |
| `v3-2c550ab8f545f046` | 10 | 0A9L, GUFB, kvitek, openeec-A9L | no | - | - | both |
| `v3-e449c592a23508e6` | 1 | A9L2/A9L2_220405 | no | page 0F writes from added code, not CART (see Surprises) | - | both |
| `v3-d444a58c98536afc` | 4 | GUF1 | no | - | - | both |
| `v3-deefb6378bb5f0a9` | 2 | GUFA | no | - | - | both |
| `v3-33f9f62467cc28fe` | 2 | GURE | no | - | - | both |
| `v3-528b2196c5c96d8c` | 1 | VP1 | no | - | - | both |
| `v3-7d3a056cd07a0da0` | 2 | KID2/300M, KID2/E290 | no | - | - | both |
| `v3-961446d3e547ee7a` | 1 | KID2/L2L | no | - | - | both |
| `v3-c50e18b93ebbafe5` | 1 | dantob 0000/0DDB | no | - | - | both |
| `v3-e03e313fd374ed16` | 1 | dantob 90DA/0DBF | no | - | - | both |
| `v3-e4b612dc7e7c56d2` | 3 | dantob 91DA, 93DA/3DBC | no | - | - | both |
| `v3-775a72c473e8b2c1` | 1 | dantob 93DA/3DAC | no | - | - | both |
| `v3-ab46879191442a0f` | 2 | dantob 87DA | no | - | - | both |
| `v3-410aa15cbc36b89a` | 6 | PE | no | - | - | - |
| `v3-0fc4cf1af89a0b99` | 1 | PE/PE MAF | no | - | - | - |
| `v3-48fad04982ccf9a2` | 1 | PE/PE_MAF | no | - | - | - |
| `v3-a6b72125109aee48` | 4 | LA3, openeec-LA3 | no | - | - | - |
| `v3-76248ade5032fa86` | 1 | LA3/LA3_MAF | no | - | - | - |
| `v3-179893db39600a5f` | 1 | LA3_SD | no | - | - | - |
| `v3-2604f6ff6d7d381a` | 1 | LA | no | - | - | - |
| `v3-9fd45e71408d98a8` | 1 | LB2 | no | - | - | - |
| `v3-a32e7c74e0f01d4c` | 1 | openeec-AA | no | - | - | - |
| `v3-ecd7f4b6e1648050` | 1 | openeec-SD8A | no | - | - | - |

### A9L

**FACT (scan.tsv, accesses.tsv; all 10 images of `v3-2c550ab8f545f046`): no.** In the windows, A9L writes the off-chip port at `2607 stb R51,[R0+92f]` and reads the ROM port at `26bd ldb R51,[R0+930]`, both inside the HSO1 interrupt (vector 0x201A), on every tick in both runs. It has one more static read, `84da ldw R14,[R0+c80]` (console status register), which never ran. It has nothing in 0900-091F or 0920-092B, its interrupt mask never enables the external interrupt (the forced run pends it once and it is never taken), and the synthetic host gets no reply. The byte search (`rawscan`) finds no absolute operand on the CART control registers anywhere in it. This matches "A9L no" in technical-notes §14.

### Addresses seen (the 112 8061 images)

Images with a counted access (static abs/idx/ptr or idle/HSI3 run), and how many of those saw it in the idle/HSI3 runs:

| Address | Register | Images | In runs | R/W |
|---|---|---|---|---|
| 0900 | IW0 low | 63 | 0 | W |
| 0901 | IW0 high = UART transmit buffer | 57 | 0 | W |
| 0902 | IW1 low | 57 | 0 | R W |
| 0903 | IW1 high = UART receive buffer | 57 | 0 | R |
| 0904, 0906, 0908, 090E | IW2, IW3, IW4, IW7 | 16, 1, 7, 6 | 0 | R/W |
| 091F | Execute Enable Register | 57 | 57 | W |
| 0920 | Transmit Control low | 63 | 0 | W |
| 0927 | Frame Length | 63 | 0 | R W |
| 0928 | CSR (read) / word store reaching CCR | 57 | 57 | R W |
| 0929 | CCR (byte store) | 6 | 0 | W |
| 092A | Test Mode Control | 35 | 0 | W |
| 092F | Off-chip port | 71 | 71 | R W |
| 0930 | ROM port | 94 | 94 | R |
| 0940-095E | DUCE DCO0-DCO7 hold/work | 23 | 23 | W |
| 0961-096E | HLOS count, keys, VFS1, HLOS ISC period/width, DUCE control/default | 21-23 | 21-23 | R W |
| 0984, 098A | `[Rn+984]`, `[Rn+98a]` table reads (base register holds a large offset; probably not window accesses) | 2, 11 | 0 | R |
| 0C80 | Console status register | 93 | 0 | R |
| 0F06-0F1C, 0F42-0FBC | A9L2_220405 and BERTHA only (see Surprises) | 1-2 | 1-2 | W |

No 8061 image touches 1200-12FF (mask option C) or 0F20-0F2B. Every 8061 CART is at page 09 (mask option A).

## The DCL code itself

FACT from disassembly (`listing`) and runs unless labelled, with X1L (`v3-b35a69675b64be0f`) as the example. The other 56 handshake images have the same handler at other addresses (`accesses.tsv`; `listing <image> <vector 4 target> ...`).

1. **Start-up** (`2147-2152`): `ldw R30,9090; jb B0,R49,2152; ldw R30,9898; stw R30,[R0+928]`. Through the word store (INFERENCE, see the rule) the CCR gets 0x98 = reset + interrupt + UART + 2400 baud, or 0x90 (CART, 2400) if the strategy's CART-mode flag is already set. The idle run of every handshake image shows the 0x98 write (`ccr_init_idle`), except CZAJL/DZA1, which writes 0x90.
2. **The handler is the external interrupt.** Vector 4 (0x2018) points at `4059`. Apart from the start-up CCR write at `2152` and the Execute Enable writes at `6e6b`/`6e8a`, every CART access in X1L is reachable only from that handler (`static_isr` = extINT). INFERENCE: the CART's INT pin is wired to the 8061 external interrupt input.
3. **UART phase** (`406b-4108`): `ldb R30,[R0+928]` (CSR), `jb B0` (receive full), `ldb R42,[R0+903]` (receive buffer), `jnb B5` (no overrun). It waits for at least five zero bytes, then collects six bytes (address, command, three parameters, check), XORs the first five into R31 (`40b1 xorb R31,R42`) and compares R31 with the sixth (`40b6`; 01 XOR 82 = 83 and 01 XOR 04 = 05) before looking at the command byte (details in [cart-register-map.md](cart-register-map.md) §5):
   - `cmpb R33,82` → `stb R32,[R0+901]`: on Echo Module ID it sends 0x01 (R32 is the address byte, checked to be 1 at `40c0`). This is the "response containing 0x01" the open tools wait for.
   - `cmpb R33,80` → CCR 0x40 (pause).
   - `cmpb R33,4` (Go CART) → set the CART-mode flag, `ldw R34,9393` → `stw R34,[R0+928]`: CCR 0x93 = reset + interrupt + CART + 19200 baud. The CBAZA family loads 0x9292 here (9600 baud).
   - otherwise CCR 0x18 (UART, 2400, interrupt) again.
4. **Synthetic-host confirmation** (`handshake` column). In 56 of the 57 handshake images the host run logs, in this order: CCR 0x18 at 2000 ms (first byte), `UTB=01` at 2050 ms (the 11th Echo Module ID byte), the Go CART value 0x93 or 0x92 at 2205 ms (the 11th Go CART byte), then the CART-mode value (0x33 in the 19200 group, 0x12 in the 9600 group, 0x32 in VET1; see Surprises) at 2210 ms. X1L: `5ms:CCR@2152=98, 2000ms:CCR@4108=18, 2050ms:UTB@40ce=01, 2205ms:CCR@4108=93, 2210ms:CCR@41dd=33`. In CART mode the handler also writes the frame length (0927), the transmit-control word (0920) and IW0 (0900), and reads IW1 (0902). DZA1 is the exception: its start-up writes CCR 0x90 (CART mode), so it takes the CART path from the first interrupt and never answers the UART bytes.
5. **The configuration comes from the calibration.** CBAZA ZA0 (`21a2-21c0`) and DZA1 (`2180-219e`) read one calibration byte (`[Rf6+e3]`, `[Rf6+cf]`). Bit 1 sets the DCL-enable flag (if it is clear the start-up skips the CCR write); bit 2 clear sets the start-in-CART-mode flag; bit 0 sets another flag whose use is UNKNOWN. FACT (`probe`): the byte is 0x06 in ZA0 (address 0xE757: enabled, UART handshake) and 0x03 in DZA1 (address 0xE61D: enabled, start in CART mode). DC/LUX0 (`21b6-21ca`) skip their CART start-up when the byte at `[Rf4+2]` is 0. FACT (`probe`): it is 0 (address 0x95C6) in all six DC/LUX0 images, so their CART is never started and they never enable the external interrupt.

INFERENCE: the 2400-baud UART handshake followed by a 9600/19200 CART frame stream is the DCL session that babroval and doncreat0r reverse-engineered (tables.md §13.1). The Echo Module ID and Go CART bytes, the 0x01 reply and the baud switch all appear in the ROM. The doncreat0r note that the CART rate is "often 9600 or 19200" fits these images: 9600 in the 81C65 (DUCE) group, 19200 in the 81C62 (off-chip port) group.

## Surprises

- **The CCR is written with word stores to the CSR address.** All 57 handshake images write the CCR as `stw Rn,[R0+928]` with both bytes equal (0x9898, 0x1818, 0x9393, 0x9292). Only the 6 DC/LUX0 images use a byte store to 0929. INFERENCE: the doubled byte makes the result the same whichever byte lane the CCR is on. A tool that looks only for writes to 0929 would miss 57 of 63 images.
- **The hardware variant shows in the baud rate.** FACT (table above and the Go CART constants): every image that drives the DUCE (81C65 RAM/CART/DUCE) loads 0x9292 (9600 baud) on Go CART and never touches the off-chip port 092F, which only the 81C61/81C62 have. CZAJL/DZA1 is one of them; its calibration starts it in CART mode at 2400, but `5202 ldw R34,9292` is still its Go CART value. Every 19200-baud image uses 092F and no DUCE. INFERENCE: two module designs, 81C65 at 9600 and 81C62 at 19200.
- **Test-mode bits in normal running.** The 19200-baud group and VET1 set CCR bit 5 (test-mode request) and write 0xA2 to the Test Mode Control register 092A in CART mode whenever a count they keep (at `[R7a+a5]` in X1L) is below 8. HWREF says this register is for supplier testing only. FACT that the code does it; why is UNKNOWN. The emulator CART is plain RAM, so this path was only seen with the synthetic host.
- **Windows used as plain RAM or console space.**
  - A9L2_220405 (`d4f3-d507`) and BERTHA (`d2c1`): code at 0xD000+ walks a zero-terminated address list (at 0xEE00 in A9L2) and copies each listed RAM word to that address + 0x0D00 (`stw R38,[R36+d00]`). This lands in 0E00-15FF, including 0F06-0FBC. INFERENCE: code added to the stock strategy that mirrors RAM into the console address space (0C00-0FFF is "Calibration Console Registers/Ports" in HWREF Table 2-4). Neither image writes 0F1F or 0F29, so the rule ignores these hits.
  - P3M (8065, in the eec-iv rows) uses 0900-09FF as plain RAM (a RAM clear and an AA/55 test sweep it) and has its peripherals at page 0F: EER 0F1F, CCR 0x98 via `stw R38,[R0+f28]`, and DUCE at 0F40+. That is mask option D. The 8065 core has no interrupts yet, so its CART handler never ran.
  - Early strategies (PE, LA, LA3, LB2, AA, SD8A) touch none of the windows, not even 092F/0930.
- **SP = 0x0900.** 22 handshake images (ANY1, C1A1, ELK1, LHBL0/1/2 and five KID2 images) load `ldw R10,900`, so the stack grows down from just below the CART. These are the `imm` rows for 0900 with R10 as destination. No stack access lands in a window.
- **0C80 console status.** 93 images contain `ldw R14,[R0+c80]` (or similar), but no run executed it. INFERENCE: it runs only when a calibration console is present (the 0D00 = 0x2A test).

## EEC-V (8065) images

Listed separately in `scan-8065.tsv` / `accesses-8065.tsv` (dynamic only, idle run, up to 20M instructions, no 8065 interrupts). On an 81C66 the 0F00-0F3F window is the EBC, not a CART, so hits there mean "CART or EBC".

| Group | Images | Class | What the windows show |
|---|---|---|---|
| CDAN4, CDAN6, CQAB1, RZASA | 27 | no | DUCE/HLOS at 0F40-0F6E (option D); 0C00-0C5D and 0C80-0C96 written and read by start-up code; 0900-09FF swept as RAM where touched. Nothing in 0F00-0F3F |
| NGIC9 | 10 | no | 0900-09FF and most of 0C00-0C7F swept as RAM; HLOS keys/registers 0F62-0F6E; single accesses at 0923/0934 inside the RAM sweep |
| CCAQA | 2 | unclear | 0900-09FF and 1200-12FF used as RAM (including 121F, which the rule takes for an EER); DUCE 0F40-0F6E; `stw R3a,[R0+f00]` (0x80C2), `stb [R0+f00]` (0x54) and `ldb R3b,[R0+f01]` at bank 1 `813a-8147`, the only access to the 0F00-0F3F CART/EBC window among the 8065 images |

The rule was built for 8061 images; for these rows "no"/"unclear" mostly reflects RAM use and missing interrupts, not the absence of a serial device.

## Limits and open points

- **Coverage check that does not use the code walk** (`rawscan`): a byte search of the 112 8061 images for `op 01 lo hi` (an indexed-mode opcode, long index off R0) with lo = 20-2B and hi = 09/0F/12. In the 49 "no" images it finds 4 matches, none at an instruction start: they sit in the inline argument bytes after a call. These are 87DA 7DAC/7DBC `5eac` and 90DA `614a` (after `call 61a2` / `call 6440`, decoding as `orb R20,[R0+1220]`), and SD8A `56d7` (after `scall 5915`, `an2b R20,[R0+920]`). So the "no" verdicts do not depend on how far the walk reached. In every "yes" image the search finds exactly one CART instruction the walk did not reach: another CCR write (`stw R42,[R0+928]` with 0x4040 = pause; X1L `4232-4236`, next to the command-dispatch table at `452d`) or, in DC/LUX0, a Receive Error Status read (`2882 ldw R32,[R0+924]`). No class changes.
- **Static is the classifier.** No CART is modelled: the window is RAM, the CART's interrupt never fires on its own, and status reads return whatever was last written. The idle/HSI3 runs therefore see only start-up and polling. The `ext` and `host` runs show the handlers but drive them with invented status values.
- **UNKNOWN:** what the CART-mode frame handler sends (which IW slots, which PIDs). The synthetic host stops at the baud switch; a CART-mode host model would be needed.
- **UNKNOWN:** whether "HSI3 low" means STI on strategies other than A9L. The HSI3 run is 30 s with default inputs and was not checked to be a complete self-test pass (the emulator's A9L KOEO test runs about 70 s of ECU time with its bench inputs). No class depends on it.
- **UNKNOWN:** the meaning of calibration bit 0 in the DCL configuration byte. Why the 19200 group uses test mode is answered in [cart-register-map.md](cart-register-map.md) §9 (INFERENCE: it lifts the fixed 8-slot minimum frame of first-level 81C62 parts, HWREF Table 16-10).
- **Pointer tracking is best effort.** It follows one straight path and does not see pointers built from RAM or tables. The `idx` rows at 0984/098A are probably ROM table reads with a large index, not window accesses.
- The P3M row and the EEC-V rows have no static pass; the identity walk and the 8061 decoder do not apply to 8065 code.
