# CART register map, read from the strategy code (2026-11-20)

This note works out what the EEC-IV strategies do with each CART register, from their disassembly and from runs, and ties it to the DCL protocol in [technical-notes.md §14](../technical-notes.md) and [tables.md §13-16](../tables.md). It follows the window scan in [window-scan.md](window-scan.md), which found which images have CART code. The file index and how to rerun the tools are in [README.md](README.md).

Labels: **FACT** = read directly from the disassembly, a ROM byte, a run log or a Ford document (cited). **INFERENCE** = a conclusion drawn from facts, with the reasoning given. **UNKNOWN** = not settled.

Ford document: HWREF = "EEC-IV Custom ICs Architecture and Hardware Reference", `research/10-sources/EEC-IV_Custom_IC_Architecture.pdf` (gitignored local file). Chapter 16 (CART) is PDF pages 341-391; Table 16-2 is on PDF page 354, Figure 16-6 on 357, Table 16-10 on 391. I rendered these three pages and read the tables from the images; the rest of chapter 16 was read through `pdftotext`.

## 1. Strategies examined

| Strategy key | Image used | Source and vehicle (from [dcl-by-strategy.md](dcl-by-strategy.md)) | Hardware (from the scan) | CART design | External-interrupt handler |
|---|---|---|---|---|---|
| `v3-b35a69675b64be0f` | `openeec-X1L/X1L.bin` (56 KB) | OpenEEC; 1991 Ranger 3.0 | 81C62: uses off-chip port 092F, no DUCE | UART 2400 handshake, then CART at 19200 | `4059` |
| `v3-55916edcdf4a3345` | `eecanalyzer/CBAZA/ZA0.BIN` (56 KB) | eecanalyzer; '94-95 Mustang/Cobra V8' (Moates) | 81C65: drives the DUCE at 0940-096E, no 092F | UART 2400 handshake, then CART at 9600 | `57d7` |
| `v3-3f861e08d444d8b5` | `eecanalyzer/DC/DC.BIN` (32 KB) | eecanalyzer; same image as LUX0/DE, which Moates gives as '87-88 Mustang 5.0 SD' (INFERENCE for DC) | uses 092F, no DUCE | CART only, 2400, broadcast schedule; switched off by its calibration | `2834` |

The three cover three model years (about 1987-88, 1991, 1994-95). X1L and ZA0 stand for the 57 handshake images (27 strategies). FACT (`cmdtable`, `runs/cmdtable.txt`): all 57, and the 8065 image P3M (at 0x493e), carry the same 17-entry command table; DC and LUX0 (6 images) do not. DC stands for the DC/LUX0 design. Every CART access in these three images is on page 09 (mask option A), as for all 8061 images in the scan.

Disassembly: `listing <image> <start> <end> [raw]` from the `dclscan` crate (built on the emulator's 8061 decoder). Lines in `raw` listings marked `?` were not reached by the identity walk. Every handler cited below was listed: X1L `4059-4560` and `6e50-6e95`, ZA0 `57d7-5d70` and `8c60-8c9a`, DC `21a8-21e0`, `2834-2a20` and `4f00-4f40`.

## 2. How the 8061 is told

- **FACT (all three images): the CART is serviced from the 8061 external interrupt**, vector 4 at 0x2018. Every CART register access except start-up and the EER writes is in that handler or in the DCL command handlers it dispatches to.
  - The handler itself has `static_isr` = extINT in `accesses.tsv`.
  - The command handlers (X1L `4232-452c`) show `static_isr` = `-`, because the code walk does not follow the dispatch (`4209-4227` pushes the handler address from the table at `452d` and executes `ret`). About 87% of that block was not reached by the walk ([window-scan.md](window-scan.md), Limits).
  - FACT (X1L, `listing X1L 2000 ffff` searched for branch and call targets): the only references into `4232-452c` from reached code are `417c scall 42f6`, `4199 scall 4311` and `4210 ldw R30,452d`, all in the external-interrupt handler. INFERENCE: nothing reaches the command handlers through a computed address.
- **FACT (HWREF §16-3.2.12, §16-4.2.6):** in CART mode the CART pulses its INT output (about 1 µs) at the start of each frame, during the idle/sync slot, if CCR bit 4 is set. In UART mode it pulses INT when the receive buffer fills or the transmit buffer empties.
- **INFERENCE:** the CART INT pin is wired to the 8061 external interrupt input.
- **FACT: there is no polling.**
  - The only CSR read in X1L and ZA0 is in the UART branch of the handler (`406f`, `57ed`), which tests bit 0 (receive full) and bit 5 (overrun).
  - The CART branch never reads the CSR, the error registers or the slot count register.
  - DC reads none of them on any reached path.
- **FACT: the handler gates itself on RAM flags.**
  - X1L: `4059 jb B1,R49` returns at once unless the DCL-enabled flag is set, and `4066 jnb B0,R49` picks UART or CART handling.
  - ZA0 does the same with R4e bits 4 and 3.
  - DC: `2834 cmpb R0,[Rf4+2]` returns when the calibration byte at 0x95C6 is 0, which it is in all six DC/LUX0 images.

## 3. Register map

Addresses are for page 09. The HWREF column is from Table 16-2 (CART mode) and Table 16-7 (UART mode).

| Addr | HWREF name | What the code writes | What the code reads or tests | Role in the code | Label and evidence |
|---|---|---|---|---|---|
| 0900-0901 | IW0 (UART: 0901 = transmit buffer UTB) | UART: `stb 01 → 0901` on Echo Module ID (X1L `40ce`, ZA0 `5850`). CART: every frame, the frame-ID word (X1L `419b`, ZA0 `5988`) | - | **CART: frame-ID word, ECU→host in slot 0.** UART: reply byte | FACT (listing; host run `UTB(0901) <- 01 at 40ce`) |
| 0902-0903 | IW1 (UART: 0903 = receive buffer URB) | CART frames 4-B: a status byte with parity (X1L `4462`, ZA0 `5c56`) | UART: every received byte (`4079`, `57f7`). CART frames 0-3: the host's command word (`4177`, `5941`) | **CART: command/status slot**, host→ECU in frames 0-3 and ECU→host in frames 4-B | FACT (listing, `carthost` runs) |
| 0904-091D | IW2-IWE | Data words: PID values, DMR values, map read-back, fault codes (code reached through `ldw R36,#0904` pointers) | Maps and parameters from the host: PID map, DMR map, memory-write data, execute address | **CART data slots**; how many is set by the command token's length nibble | FACT (listing, runs). DC reads IW7 (`286d`); its IW4 read (`28be`) is on the mode-0x11 path, which cannot be reached (§10) |
| 091F | EER (Execute Enable Register, a RAM-chip register, not CART) | `0xAA` just before calling a RAM address that DCL command 45 delivered, `0x00` after (X1L `6e6b`/`6e8a`, ZA0 `8c7b`/`8c95`) | - | **Unlocks running code out of RAM** for a DCL download | FACT (code); FACT (HWREF §14-4.4: 0xAA enables the slave program counter's address outputs, so code can run from RAM; any other value disables them) |
| 0920-0921 | Transmit Control Register (TCR) | Word store every frame: bit s = 1 makes slot s a transmit slot (X1L `41ec`, ZA0 `59c6`, DC `28f2` from a ROM table) | - | **Slot direction per frame** | FACT (listing); values in the runs: 0001, 0003, 0011, 007D, 007F |
| 0922-0925 | TVESR, RESR (transmit-verify and receive error status) | - | No reached read. DC has `2882 ldw R32,[0924]` (RESR) behind a jump that skips it | Not used | FACT (scan: no other access in any 8061 image) |
| 0926 | Slot Count Register | - | No access | Not used | FACT (scan) |
| 0927 | Frame Length Register (FLR) | Every frame: length nibble + 1 (X1L `41e2`, ZA0 `59c1`); DC writes 8 (`28cf`) | DC reads it (`2868`) but overwrites the value before using it | **Slots per frame** | FACT (listing) |
| 0928 | CSR (read only; writes are not stored) | Word stores whose high byte goes to the CCR (see §4) | UART branch: bit 0 receive full, bit 5 overrun | **UART status**; never read in CART mode | FACT (listing; HWREF Table 16-2 note 2, Table 16-8) |
| 0929 | CCR (write only) | Start-up, Go CART, every CART frame (X1L/ZA0 through the word store to 0928; DC `21ca stb 10`) | - | **Mode, baud, interrupt enable, pause, reset** | FACT; values in §4 |
| 092A | Test Mode Control (TMCR; HWREF: supplier testing only) | X1L group only: `0xA2` when the frame has fewer than 8 slots, otherwise `0x00` (`41e7`) | - | **Override of the fixed FLR bit on first-level 81C62s** (§9) | FACT (code); INFERENCE (reason) |
| 092B, 093A-093D | -, test status/node | - | No access | Not used | FACT (scan) |

Other page-09 addresses these strategies use are not CART: 092F (81C61/62 off-chip I/O port) and 0930 (ROM port), both in the HSO1 interrupt, and 0940-097F (DUCE, ZA0 only).

## 4. The CCR and the word store to 0928

**The word store reaches the CCR.** X1L and ZA0 never store a byte to 0929. They write the CCR with word stores to 0928, with both bytes equal.

- The scan called this an INFERENCE from the emulator's bus model. Ford's documents support it directly:
  - FACT (HWREF Figure 16-7 note 2): an even address reads or writes bits 0-7 and an odd address bits 8-15.
  - FACT (HWREF §16-5): the MBus is 8 bits wide.
  - FACT (`02-processors/8061/technical-notes.md` §5.2, HWREF App. A-2): a data word write is two strobes, and the strobe toggles A0 of the data address register.
  - FACT (HWREF Table 16-2): 0928 is the read-only CSR and a write to it is "not stored"; 0929 is the write-only CCR.
- So a word store to 0928 puts the low byte on 0928, where it is dropped, and the high byte on 0929.
- **INFERENCE (now resting on Ford text, not on the emulator):** the CCR gets the high byte. Doubling the byte would make the store work even if the byte lanes were the other way round.

**CCR bits (FACT, HWREF Table 16-3):** bits 0-1 baud (00 = 2400, 01 = 4800, 10 = 9600, 11 = 19200); bit 3 = 1 UART, 0 CART; bit 4 interrupt enable; bit 5 test-mode request; bit 6 pause; bit 7 software reset. Bit 3 can be changed only together with a reset (§16-4.2.2).

| Value | Where (X1L / ZA0 / DC) | Meaning | Label |
|---|---|---|---|
| 0x98 | start-up `2152` / `216a` | reset + interrupt + UART + 2400 | FACT |
| 0x90 | start-up, if the start-in-CART flag is set (DZA1) | reset + interrupt + CART + 2400 | FACT ([window-scan.md](window-scan.md)) |
| 0x18 | UART handler, every received byte (`4108` / `58a1`) | interrupt + UART + 2400, no reset | FACT |
| 0x93 / 0x92 | Go CART (`40fa` / `5893`) | reset + interrupt + CART + 19200 / 9600 | FACT (run: `2205ms CCR <- 93 at 4108`, `<- 92 at 58a1`) |
| 0x10 \| baud | CART handler, every frame (`41dd` / `59bc`) | interrupt + CART + current baud | FACT (run: 0x12 ZA0, 0x30 X1L at 2400) |
| + 0x20 | X1L group, frames shorter than 8 slots | test-mode request (allows the TMCR write) | FACT (run: 0x33, 0x30) |
| 0x40 | command 0x80 (UART `40da`, CART `4232`) | pause, interrupt off, CART | FACT (code) |
| 0x10 | DC start-up `21ca` (byte store) | interrupt + CART + 2400, no reset | FACT |

**There is no baud table and no divisor.**
- FACT (HWREF §16-3.2.3, Table 16-4): the CART divides its own 4.9152 MHz crystal, selected by CCR bits 0-1.
- FACT (code): X1L keeps those two bits in RAM byte `[R7a+96]` (0x516); ZA0 keeps them in `[R76+54]`.
  - Go CART writes 3 there (X1L `40e8`) or 2 (ZA0 `5881`).
  - Command 0x81 copies the host's parameter byte there unmasked (X1L `451b-451f`; ZA0 `5d5c`).
  - The handler ORs in 0x10 every frame.
- INFERENCE: a parameter byte with bits above bit 1 would also set CCR mode, pause or reset bits, because nothing masks it.
- FACT (run): command 81 with parameter 00 moved X1L from 19200 to 2400 (`CCR(0929) <- 30`), as in babroval's capture, whose later columns are at 2400.

## 5. UART phase (2400 baud, 8 data bits, 2 stop bits)

**FACT (HWREF §16-4.1):** the UART frame is a start bit, 8 data bits and 2 stop bits, which matches the "8N2" of tables.md §13.

**FACT (X1L `406b-4108`, ZA0 `57e9-58a1`):** a message is at least five 0x00 bytes, then six bytes: address, command, three parameters, check.

- The byte counter (`[R7a+94]`, 0x514) counts up to 5 on zero bytes. A non-zero byte before the fifth resets it to 0.
- Once the counter is at 5, further zeros leave it at 5 and clear the XOR. So any run of five or more zeros works as the lead-in.
- The next six bytes are stored at 0x50E-0x513 (ZA0: 0x648-0x64D). The first five are XORed into `[R7a+95]`.
- After the sixth byte the XOR is compared with it (`40b6`).
- Eleven bytes is therefore the shortest message, not a fixed length. Echo Module ID `00 00 00 00 00 | 01 82 00 00 00 | 83` and Go CART `… | 01 04 00 00 00 | 05` fit, because 01^82 = 83 and 01^04 = 05.

**Accepted messages (FACT, code):**

| Address | Command | Action |
|---|---|---|
| must be 0x01 (`40c0`) | 0x82 Echo Module ID | write the address byte 0x01 to the UTB (0901): the one-byte reply |
| 0x01 | 0x80 | CCR 0x40 (pause, interrupt off) |
| 0x01 | 0x04 Go CART | set the CART-mode flag, baud byte = 3 (X1L) or 2 (ZA0), frame counter = 0x0F (so the next frame is frame 0), error word = 0xBC1F, CCR 0x93/0x92 |
| 0x01 | 0x05 (ZA0 only, `5862-5877`) | copy parameters 1 and 2 to `[R7e+eb]`, `[R7e+ec]`. Purpose settled by part 2: an alternate calibration set for N power-ups ([resolved/commands.md](resolved/commands.md) §7a) |

Any other byte, or a parity or overrun failure, resets the counter and rewrites CCR 0x18.

## 6. CART phase: frames and blocks

**FACT (HWREF §16-3.1, Figure 16-3):**
- A frame is an idle slot (24 bits low), a sync word 0x0000, then FLR information-word slots IW0, IW1, …. Each slot carries one 16-bit word, low byte first.
- The CART is the link master: it sends the idle and sync slots.
- Each IW slot is either transmit or receive according to the TCR.
- A receive slot in which no start bit arrives loads 0xFFFF and sets the receive-error bits (§16-3.3.2).
- At the end of a frame the TCR resets to 0x8000 (§16-3.2.6).

**FACT (X1L `410f-41ec`, ZA0 `58a8-59c6`): the strategy groups frames into blocks of 16.**
- R9d (ZA0 R4f) counts frames 0-F. At each interrupt the handler increments it and builds the coming frame.
- Slot use within a frame:

| Slot | Frames 0-3 | Frames 4-B | Frames C-F |
|---|---|---|---|
| IW0 (TCR bit 0 always set) | ECU frame-ID word | same | same |
| IW1 | **host → ECU command word** (receive) | **ECU → host status byte** (transmit) | receive, not used |
| IW2 … IW(n) | data, direction set by the command | data | data |

**IW0, the frame-ID word.**
- FACT (`4184-419b`): low byte = min(Ra8 >> 7, 0xFA). High byte = parity nibble, then the frame number in bits 8-11.
- FACT: Ra8 is the RAM word that PID 01 reads (PID table entry 1, `459a: a8 00 84`). ZA0 uses Rac, its PID 01 source.
- INFERENCE: PID 01 is engine speed (doncreat0r's name N), so IW0 carries a coarse engine speed.
- FACT (runs): with the engine stopped the host sees `00 A0, 00 B1, 00 82, 00 93, 00 E4, 00 F5, 00 C6, 00 D7, 00 28, 00 39, 00 0A, 00 1B, 00 6C, 00 7D, 00 4E, 00 5F`. That is the byte sequence in every column of babroval's `DCL_communication_map.pdf`. It is also what the parity rule (§8) gives for frame numbers 0-F with a zero data byte (high byte = (0xA ⊕ f) << 4 | f), so the match confirms the frame-ID layout and the parity rule, not more.

**IW1 in frames 0-3: the host's command block.**
- FACT (`4167-4181`): the word received in frame f (f ≤ 3) is checked for parity. Its high nibble is cleared and it is stored at 0x518 + 2f (ZA0 0x3BE + 2f).
- FACT (`4123-4164`): when the frame counter wraps to 0, the four words are copied to 0x520-0x527.
  - If any of the four words failed the parity check, they are first replaced by a default block: command 0, all other words 0, length nibble from calibration `[Rf6+9]`. FACT: the test is `[R7a+a9]` bit 4 (`412e-4150`), which is bit 12 of the error word at 0x528, the bit the parity check sets for command words (`4174 ldb R35,c`, `4355`). A silent slot (0xFFFF) fails the check. The calibration byte is 1 in X1L, which gives the 2-slot frames seen before any command and after every block in which the host is silent (runs: FLR 2 in blocks 0-1, 4 and 12 on).
- The four words, as the code uses them:

| Frame | Copied to (X1L) | Code use | babroval/doncreat0r value |
|---|---|---|---|
| 0 | 0x520 | bit 0 must be set or no command is dispatched (`4209-420d`) | `01 B0` |
| 1 | 0x522 | if it is not 0x0FFF, the data slots are not transmitted (`41b1-41bb`) | `FF 5F` |
| 2 | 0x524 (command) / 0x525 (length nibble) | command code / frame length − 1 | the command token, e.g. `21 F6` |
| 3 | 0x526 | parameter: baud bits for 0x81, DMR base address >> 4 for 0x22 | `00 A0` |

- FACT (from the two points above): the data slots are sent only when the host sends frame-1 word 0x0FFF with valid parity, which is `FF 5F` on the wire. A silent frame 1 fails the parity check and the default block (frame-1 word 0) replaces the whole block. So `FF 5F` works as an enable key.
- INFERENCE: the frame-0 word 0x001 may be the module address, as in the UART phase (address byte 0x01). Why 0xFFF: the ROM compares the whole word with 0x0FFF (FACT); that it is a key with all twelve data bits set is INFERENCE ([resolved/commands.md](resolved/commands.md) §1).

**IW1 in frames 4-B: status bytes.**
- FACT (`444d-4467`; table at X1L 0x4560, ZA0 0x5DA2): a 16-entry table of RAM addresses, zero for frames 0-3 and C-F. For frames 4-B the handler sends the byte at that address, with parity, and sets TCR bit 1. X1L's entries:

| Frame | Address | Content (from the code) |
|---|---|---|
| 4 | 0x524 | the command now being executed |
| 5 | 0x51C | the command word being received in this block |
| 6, 7 | 0x528, 0x529 | the DCL error/status word, low and high byte (§8) |
| 8, 9 | 0x52C, 0x52D | the DMR base address (command 0x22 sets it from the parameter × 16) |
| A, B | 0x200A, 0x200B | two ROM bytes from the image header |

- FACT (runs): X1L sends `70 D0`, `E2 60` in frames A/B (ROM 200A/200B = 70 E2). ZA0 sends `17 C0`, `FA F0` (17 FA).
- INFERENCE: the per-car bytes in frames A and B of babroval's capture (`FA F0`, `1D 60`) are that car's ROM bytes 200A/200B (FA 1D).

**Length nibble and FLR.**
- FACT (`41cb-41e2`): FLR = nibble + 1. The data slots are IW2 … IW(nibble), so nibble − 1 of them (`4283-4298`).
- FACT (runs): command `21 F6` (nibble 6) gave FLR 7, with IW2-IW6 carrying five PID values per frame.
- INFERENCE: this is doncreat0r's "length in low nibble of 2nd byte".
- Babroval's capture shows four data words per frame for nibble 6, and in its `41 96` column the host itself sends only four map words per frame. FACT (code): a silent map slot is stored as PID 0 (`42b4-42be`), and PID 0 is skipped when values are sent (`424d`), so its slot is not transmitted. FACT (run `runs/carthost-X1L-map4.txt`, host sending four map words): the PID-read frames then carry four data words (TCR 003D). INFERENCE: this explains the four words in the capture.

## 7. Command table and dispatch

**FACT (X1L `4209-4231`):** the command byte is looked up in a table of 17 three-byte entries (code, handler address). A return address (`444d`, the IW1 status code) is pushed first, so every handler ends by filling IW1.

**FACT (`4123-412c`, `41a3-41af`): when a command runs.**
- Codes with bit 5 set (0x2x) run in every frame.
- All others run in every frame except the frame-0 interrupt.
- Codes with bit 6 set (0x4x) also run at the wrap with the old command, so the data slots of frame F are still read.

The token is the command byte plus a high byte (parity, then the length nibble), as in doncreat0r's list.

| Code | X1L handler | ZA0 handler | doncreat0r token | What the code does | Label |
|---|---|---|---|---|---|
| 01 | 4348 | 5b28 | H `01 A1` clear DCL error/flag | error word &= 0x1000 | FACT (code) |
| 02 | 4330 | 5b10 | C `02 91` clear codes | clears 5 bytes at 0x07C0 (ZA0: 8 bytes at 0x0863) | FACT (code); INFERENCE that these are the stored-code bits |
| 03 | 446a | 5c5e | A `03 81` get status | nothing (the handler is a bare `ret`); the status bytes go out in frames 4-B anyway | FACT (code, run) |
| 21 | 4241 | 5a1b | G `21 F6` read PID values | for each data slot: PID number from the map row of this frame, PID table entry → RAM byte or word, shifted, 12 bits + parity → IWs, TCR bit set | FACT (code; run: every value matched the RAM it names) |
| 22 | 4380 | 5b6c | K `22 C6` read DMR values | bytes at (DMR base + offset from the DMR map) → data slots | FACT (code) |
| 23 | 436a | 5b49 | (not listed) | sends the PID map back (ZA0: the entries of its shared map with bit 3 of the high byte set) | FACT (code); doncreat0r's F `00 5E` uses command 00, which is not in the table |
| 24 | 4364 | 5b44 | J `24 2E` read DMR map | sends the DMR map back (ZA0: the entries with bit 3 clear) | FACT (code) |
| 25 | 4470 | 5c5f | D `25 3E` run KOEO/KOER | X1L: sets R49 bit 3, then the code-sending path of 26, using the list at 0x382 instead of 0x396. ZA0: sets R4e bit 1 and sends 16-bit words from 0x72A, two per frame | FACT (code); INFERENCE that the flag starts the self-test |
| 26 | 446b | 5ce7 | B `26 0E` read codes | X1L (`446b-451a`): sets R49 bit 4; once the background code sets R49 bit 2, from frame 0 on it sends one code byte per frame in IW(nibble) and the byte 16 further on in IW(nibble−1), keeping its place in `[0x504]`. ZA0 (`5ce7-5d5b`): two codes per frame, each fetched by `call 2e06` | FACT (code; run: X1L `15 E0` = code 15, ZA0 `12 C5` = code 512, each in frame 0, the only code stored) |
| 27 | 4526 | 5d67 | L `27 1E` read PID + DMR | calls 22 then 21 | FACT (code) |
| 41 | 42a8 | 5a81 | E `41 96` transmit PID map | stores the low byte (ZA0: the whole word) of each received data slot in the map row of that frame, 13 bytes per row (ZA0 12 bytes = 6 words) | FACT (code; run: map received, then used by 21) |
| 42 | 429f | 5a7c | I `42 A6` transmit DMR map | the same for the DMR map. X1L keeps two maps (PID 0x618, DMR 0x548). ZA0 has one map at 0x650 for both: 21 uses entries whose high byte has bit 3 set (`5a27`), 22 uses the others as 11-bit offsets (`5b8c-5b8f`) | FACT (code); INFERENCE: this is what the `8` nibble in babroval's map words (`01 38`, `11 28`) marks |
| 43 | 43b7 | 5bab | (not listed) | memory write: address from IW2/IW3, then up to 10 bytes (FFFF = skip), XOR check | FACT (code); the bytes are stored before the check |
| 45 | 440d | 5c01 | (not listed) | frame 0: address from the low bytes of IW2 (low) and IW3 (high), checked against the XOR in IW4, stored at `[0x52a]` (0 if a parity or XOR check fails; X1L `440d-4449`). Background code then reads `[R7a+aa]` = 0x52A, writes EER = 0xAA, calls that address, writes EER = 0 (`6e54-6e8a`) | FACT (code, both ends listed in X1L); INFERENCE: 43 + 45 load and run code in RAM |
| 46 | 42c7 | 5aa0 | (not listed) | frames 0-C: IW2 → a 13-word table (0x52E; ZA0 0x710) as (value & 0x3FF) with high byte 0xA4 | FACT (code); purpose settled by part 2: an A/D input override ([resolved/commands.md](resolved/commands.md) §3) |
| 80 | 4232 | 5a0c | (not listed) | CCR 0x40 (pause, interrupt off), leave the handler | FACT (code) |
| 81 | 451b | 5d5c | M `81 74` switch baud | baud byte = parameter | FACT (run) |

- doncreat0r's Q `41 1E` is command 41 with nibble E (14 slots), not a separate "stop PID flow" command. INFERENCE from the table.
- doncreat0r's R `FF 5F` is the frame-1 word. INFERENCE from the table.

**PID table.**
- FACT (X1L 0x459A, ZA0 0x5DDC): 3 bytes per PID, in the order RAM address low, address high, flags.
- Flag bit 7 = word (else byte). Bits 0-3 = right shift. The value is sent as 12 bits.
- First X1L entries: PID 01 → `[00a8]` word >> 4; 02 → none (address 0); 03 → `[07bd]` byte; 04 → `[00be]` word; 05 → `[0112]` word >> 6; 06 → `[0110]` >> 6; 07 → `[0114]` >> 6; 08 → `[0118]` >> 6; 09 → `[011e]` >> 6; 0B → `[010e]` >> 6.
- INFERENCE: 0x010E-0x011E are A/D results, which fits doncreat0r's "I"-prefixed raw-input names (IACT, IECT, IEGR, IEGO, ITP, IVCAL).

## 8. Vertical parity and the error word

**Parity (FACT):**
- HWREF §16-7 gives Ford's own parity rule for 16-bit CART words: parity nibble N3 = A ⊕ N0 ⊕ N1 ⊕ N2. A word is valid when the four nibbles XOR to A.
- This is the doncreat0r `VPARITY` formula in technical-notes §14.4, so that formula is Ford's, not just a community reconstruction.
- Transmit: X1L `4311-432f` and ZA0 `5af1-5b0f` clear the top nibble of the high byte and insert the parity.
- Receive: X1L `42f6-4310`, ZA0 `5ad6-5af0` and DC `2988-29a5` check it.
- On a failure X1L and ZA0 set bit R35 of the error word (`4355`).

**The error/status word** is at X1L `[R7a+a8]` = 0x528 and ZA0 `[R76+4e]`. It is sent in frames 6/7 (FACT).
- Go CART sets it to 0xBC1F; command 01 ANDs it with 0x1000.
- FACT: bit 12 (command-word parity) is also the trigger for the default block at the end of each block, and is cleared there (`412e-4138`). The runs show it in frame 7 of a silent block: `50 F0` (bits 12 and 14).
- FACT: bit numbers set on parity failure: 0x0C command words; 5 PID map; 6 DMR map; 4 command 46; 0-3 memory write; 0x0A-0x0B execute address.
- FACT: commands 25/26 set bit 0x0E (`44b1-44b4`).
- FACT (`6e54-6e5d`): the RAM call for command 45 runs only if `error & 0x8C0F` = 0.
- The other bits: every bit's setter and reader is settled by part 2 ([resolved/commands.md](resolved/commands.md) §7; bits 7-9 are never set).

## 9. Test mode in the 19200-baud group

- **FACT (X1L `41cb-41e7`):** when the frame is shorter than 8 slots, the CCR gets bit 5 (test-mode request) and the TMCR 0x092A gets 0xA2. Otherwise the TMCR gets 0x00. ZA0 has no such code; it never writes 092A (`59b6-59c6`).
- **FACT (HWREF §16-8.2, Figure 16-20):** TMCR bits 4-7 = 1010 enter test mode; bit 1 is "not used".
- **FACT (HWREF Table 16-10, design level EA, the first production level, 37% shrink, mask option A):**
  - Quoted: "Bit 4 of the Frame Length Register is fixed at '1' which allows a minimum of eight and a maximum of fifteen IW slots per frame for normal CART operations. For manufacturer CART testing, bit 1 of the Test Mode Control Register is used to override the state of bit 3 of the Frame Length Register to allow a minimum of zero and a maximum of fifteen slots per frame."
  - From level RBA on, the FLR bit is programmable and TMCR bit 1 does nothing.
  - Figure 16-6 note 3 says the same, with "bit 3", for 81C62 part N7500020FSC111 ('88 model year). A minimum of eight slots means bit 3 (value 8); Table 16-10's "bit 4" looks like a slip.
- **INFERENCE:** 0xA2 is the entry code plus TMCR bit 1. The 81C62 strategies set it so that frames shorter than eight slots work on first-level 81C62 parts.
  - The 81C65 (ZA0 group) is a later part and does not need it.
  - DC only ever loads FLR 8 or 10, so it never needs it.
  - This answers the open point in [window-scan.md](window-scan.md) "why the 19200 group uses test mode".
- VET1 is in the 9600 group but also writes 092A ([window-scan.md](window-scan.md)). It was not looked at here.

## 10. DC (and LUX0): an older broadcast design

FACT (DC listing `2834-2987`, start-up `21c4-21db`):
- **Start-up.** It writes CCR 0x10 with a byte store to 0929: CART mode, 2400, interrupt on, no reset, no UART phase. It sets mode byte `[0364]` to 0xFF.
- **The interrupt handler:**
  - It reads IW7 (`286d`). If the low byte is 0xFF (a silent slot) it uses mode table 0x4FA8: FLR 8, TCR from a ROM word (0x0003: IW0 and IW1 transmit, IW2-IW7 receive). Otherwise it re-uses the mode in `[0364]`.
  - For each transmit slot it walks a ROM list of (selector, RAM address) entries. The selector's low nibble is a frame phase and its high nibble a period. It copies the chosen RAM word into the slot unchanged (`2944 stw R38,[R42+900]`).
  - The frame counter is Ra3, 0-F.
- **Parity.** The handler adds no parity. In the run every word carried valid parity except the first frame's (all zeros), so other code builds the words. INFERENCE: it is the code at `4f0a-4f3d`, which writes 0x35E using the frame counter. Not traced in full.
- **The host cannot change the mode on any path found.** The code that takes a mode from the host (`2882-2897`: RESR bit 7 check, parity check of IW7, then modes 0x10 / 0x11 with tables 0x4FAE/0x4FB4) sits behind `2877 sjmp 288a` and was not reached. The only writers of `[0364]` by absolute address are start-up (`21d8`/`21db`, 0xFF) and `28ca`, which stores R42 = 0xFF on every reachable path. Writes through a pointer were not excluded (`8275` writes `[Rf2+364]`, but with a non-zero base). So, as far as traced, the 0x10/0x11 tables are never used and the frame schedule never changes.
- **Run.** With the calibration byte patched (`carthost DC/DC.BIN 6 95c6=01`) the module broadcast 8-slot frames at 2400 from 8 ms after reset. IW0 carried words with frame-ID high bytes; IW1 alternated `00 A0` / `2C 40`. Unpatched, all six DC/LUX0 images leave the CART off ([window-scan.md](window-scan.md)).
- **INFERENCE:** this is an earlier DCL design than the handshake strategies. It is a fixed broadcast with host requests in slot 7, with the request path cut out by the jump at `2877` in the code itself (not by a calibration byte).

## 11. The synthetic CART host (`carthost`)

`carthost` runs an image from reset with the UART handshake of the scan, then models the CART frame cycle (the model is described at the top of `tools/src/bin/carthost.rs`). The host sends babroval's command layout. Run logs: `runs/carthost-X1L.txt`, `runs/carthost-ZA0.txt`, `runs/carthost-DC.txt`, and `runs/carthost-X1L-map4.txt` (the host sends four PID map words per frame, as in babroval's capture). Two X1L runs gave identical output.

Lines read: time, block, baud, FLR, TCR, frame, then one word per slot as "low high"; `[..]` = host word, `....` = silent receive slot (0xFFFF), `!` = parity failure. X1L excerpt:

```
2205.06ms CCR(0929) <- 93 at 4108  19200bd CART int reset
2211.07ms b0  19200 FLR=2  TCR=0001 F0: 00 A0 ....
2381.10ms b2  19200 FLR=2  TCR=0001 F2: 00 82 [81 74]
2455.23ms CCR(0929) <- 30 at 41dd  2400bd CART int test
4354.88ms b5   2400 FLR=5  TCR=0001 F2: 00 82 [41 96] .... .... ....
4564.88ms b5   2400 FLR=5  TCR=0003 F5: 00 F5 41 F0 .... .... ....
5354.89ms b6   2400 FLR=7  TCR=0001 F0: 00 A0 [01 B0] [01 38] [11 28] [09 B8] [0D F8] [0E C8]
6794.91ms b7   2400 FLR=7  TCR=007d F0: 00 A0 [01 B0] 00 A0 DF 80 00 82 00 28 00 A0
            slot 3 PID 11: table 45ca -> [0366] byte >>0 = 0df; word value 0df
12214.96ms b11  2400 FLR=5  TCR=0011 F0: 00 A0 [01 B0] .... .... 15 E0
```

**FACT (runs, under the model):**
- What matches babroval's capture: the frame-ID words, the command echoes (`41 F0`, `21 90`, `26 E0` in frames 4/5; 4 hits each in the ZA0 and X1L logs) and the baud switch to 2400.
- How much that proves:
  - The frame-ID words follow from the parity rule with a zero data byte (§6), so they test the layout and the rule, not the strategy's data.
  - The host's words in frames 0-3 (`01 B0`, `FF 5F`, `81 74`, ...) are copied into the model from babroval's map (`Host::word` in `carthost.rs`). The echoes show that the strategy accepts and reflects them.
  - Frames A/B do not match: ZA0 sends `17 C0` / `FA F0` (its ROM bytes 200A/200B = 17 FA) and X1L sends `70 D0` / `E2 60`, where babroval shows `FA F0` / `1D 60`. INFERENCE: those are his car's 200A/200B; that ROM is not in the corpus.
- All 240 PID words of each run matched the RAM their table entry names, read at the end of the frame. Some PIDs (02, 12 in X1L) have address 0 in the table and always send 0.
- ZA0 returned `12 C5`, which is the "REAL FAULT CODE 512" word in babroval's capture. This is weak corroboration: 512 (Keep Alive Memory) is a code that any freshly reset ECU may store, and the emulator starts from a cold reset.

**Limits:**
- These are facts about what the code does with this model, not about a vehicle.
- The model does not raise the transmit-empty interrupt after the 0x01 reply.
- It holds the CSR at 0 in CART mode and keeps no error registers.
- It does not delay slots.
- Engine inputs are the emulator's idle defaults (engine stopped).

## 12. Unresolved

Settled since by DCL part 2 ([resolved/](resolved/README.md), [`emulator/docs/plans/dcl.md`](../../../emulator/docs/plans/dcl.md) §3.1), FACT unless marked:
- Every bit of the error/status word ([resolved/commands.md](resolved/commands.md) §7), command 46 (an A/D input override, §3) and ZA0's UART command 0x05 (an alternate calibration set, §7a).
- The frame-1 data-enable value: compared with 0x0FFF as a whole word (§1); that it is a key is INFERENCE.
- IW1 in frames C-F: receive slots that no code reads (§1).
- How the link recovers from command 0x80: only through the strategy's init, a power-on or the self-test line while a request starts a self-test (§5).

Still open:
- INFERENCE, not checked on hardware: that the CART INT pin drives the 8061 external interrupt. The CCR byte lane is FACT from HWREF Figure 16-7 note 2 (§14.7), not measured.
- Not done: DZA1 (starts in CART mode), VET1 (9600 with test mode), the 19200-group images other than X1L, and P3M (8065; same command table at 0x493E and the same CCR start-up pattern at `21ab-21b2` on page 0F, not run because the 8065 core has no interrupts).
- The code walk does not reach the command handlers, so `accesses.tsv` undercounts IW2+ accesses; the handler addresses in §7 come from the command table and `listing ... raw`, not from the walk.
- The DC broadcast schedule (which RAM words go in which slot and frame) was not decoded in full.

## 13. Reproduce

```
cd research/06-diagnostics/dcl-research/tools
CARGO_TARGET_DIR=<scratch>/target cargo build --release
<scratch>/target/release/listing X1L 4059 4300            # handler; add `raw` to see unreached lines
<scratch>/target/release/hexdump X1L 452d 33              # command table
<scratch>/target/release/hexdump X1L 4560 20              # IW1 status table
<scratch>/target/release/cmdtable > ../runs/cmdtable.txt
<scratch>/target/release/carthost X1L 20 459a:0524:0618:d:1 > ../runs/carthost-X1L.txt
<scratch>/target/release/carthost X1L 20 459a:0524:0618:d:1 map4 > ../runs/carthost-X1L-map4.txt
<scratch>/target/release/carthost CBAZA/ZA0 20 5ddc:03ca:0650:c:2 > ../runs/carthost-ZA0.txt
<scratch>/target/release/carthost DC/DC.BIN 6 95c6=01 > ../runs/carthost-DC.txt
```

## 14. What a CART model in the emulator would need

This section lists what the emulator would have to model so that a strategy's own DCL code runs against a host, and what is still UNKNOWN. §14.1-§14.6 describe the emulator as of main `ecfc395`, before the model existed. The model built from them (branch `dcl-model`, `emulator/src/cart.rs` and `emulator/src/dcl.rs`) and the choice it makes for each UNKNOWN are in §14.7.

### 14.1 What the emulator does today (FACT, `ecfc395`)

- `emulator/src/bus.rs`: the 8061 window 0x0900-0x09FF (`EXT_IO`) is plain RAM. The only exception is `input_ports`, a list of read-only levels (A9L's 0x0930). A word store to an even address writes the low byte there and the high byte to address + 1, so `stw 0x9898,[0928]` leaves 0x98 in RAM bytes 0928 and 0929.
- `emulator/src/periph.rs`: the external interrupt has its pending and mask bit (`irq::EXT_INT` = 4, vector 0x2018), and the CPU takes it like any other interrupt. The peripheral model sets pending bits only for HSI0/HSI1 transitions, HSI data, timer overflow, A/D done, HSO2 and HSO1 (every `int_pending |=` in `emulator/src` is in `periph.rs`), so bit 4 is set only if the strategy itself writes the pending register (SFR 0x09). The `dclscan` tools set `periph.int_pending |= 1 << 4` themselves.
- The 8065 core takes no interrupts (`cpu65.rs` header: "Interrupts are not taken (plan phase V1)"; `bus65.rs` likewise), so P3M's page-0F CART code cannot run at all.
- Emulated time is counted in CPU states, `periph::STATES_PER_SECOND` = 5,000,000.
- `eec-bench` and the planned UI and MCP server share one command layer, `emulator/src/session.rs` (`enum Command`). The only diagnostic output there today is `codes`, which reads STO.

### 14.2 Registers

Per CART page (nn = 09 for every 8061 image in the corpus, 0F for P3M):

| Address | Model | Basis |
|---|---|---|
| nn00-nn1D (IW0-IWE) | 15 words the CPU reads and writes freely. In CART mode the CART reads transmit slots from them and writes received words into them | FACT (HWREF Table 16-2; §3 above) |
| nn01, nn03 in UART mode | nn01 is the transmit buffer: a CPU write starts sending a byte. nn03 is the receive buffer: a received byte appears there | FACT (HWREF Table 16-7, 16-8) |
| nn1F (EER) | Not CART, but used by the DCL code: 0xAA before running code in RAM, 0 after. A plain byte is enough unless the model enforces "no execution from RAM without 0xAA" | FACT (HWREF §14-4.4; §3) |
| nn20-21 (TCR) | Word written by the CPU every frame; the CART resets it to 0x8000 at the end of each frame | FACT (HWREF §16-3.2.6) |
| nn22-26 (TVESR, RESR, SCR) | Read-only status. No strategy examined reads them on a reached path. They can start as zero, but a silent receive slot should set its RESR bit | FACT (HWREF §16-3.3.2; scan) |
| nn27 (FLR) | Slot count, low nibble | FACT |
| nn28 | **Two registers.** A CPU read returns the CSR (bit 0 receive full, bit 1 transmit empty, bit 2 = UART mode, bit 5 overrun). A CPU write is dropped | FACT (HWREF Table 16-2 note, Table 16-8) |
| nn29 | **CCR**, write only: baud (bits 0-1), UART/CART (bit 3), interrupt enable (bit 4), test-mode request (bit 5), pause (bit 6), reset (bit 7). Its value must be kept apart from the CSR, so that the word store to nn28 sets the CCR from its high byte without changing what the CPU reads back at nn28 | FACT (bits, HWREF Table 16-3); INFERENCE (high byte lane, §4) |
| nn2A (TMCR) | Accept writes. If the model enforces the first-level 81C62 rule (FLR minimum of 8), then 0xA2 written with CCR bit 5 set lifts it | FACT (code); INFERENCE (reason, §9) |

The page has to come from the image, not be fixed at 09. The scan's `mask_option` column gives it for the corpus; the EEC-V plan (`emulator/docs/plans/eec-v.md` X1) already asks for a per-image map of peripheral windows.

### 14.3 Timing

- The CART runs from its own 4.9152 MHz crystal. Baud = 2400 × 2^(CCR bits 0-1), so 2400, 4800, 9600 or 19200 (FACT, HWREF Table 16-4).
- UART mode: one byte is a start bit, 8 data bits and 2 stop bits, 11 bit times; 4.58 ms at 2400 (FACT, HWREF §16-4.1). The scan host used 5 ms per byte.
- CART mode: a frame is an idle slot, a sync slot and FLR information-word slots, each slot 24 bit times, so (2 + FLR) × 24 bit times per frame. At 19200 and FLR 7 that is 11.25 ms. This is the model `carthost` uses (FACT, HWREF §16-3.1 and Figure 16-3).
- UNKNOWN: at which point in a slot the CART takes a transmit word from its IW register, and when a received word becomes visible to the CPU. `carthost` reads and writes all slots at the end of the frame. A strategy that writes an IW late in a frame could behave differently on real parts.

### 14.4 Interrupt path

- UART mode, CCR bit 4 set: set the external-interrupt pending bit when a received byte lands in nn03 (CSR bit 0 set) and when the transmit buffer empties after a write to nn01 (CSR bit 1 set). FACT (HWREF §16-4.2.6). `carthost` does not model the transmit-empty interrupt.
- CART mode, CCR bit 4 set: set the pending bit once per frame, at the start of the frame, during the idle/sync slot. FACT (HWREF §16-3.2.12). The strategy then builds the next frame (§6).
- CCR 0x40 (pause, interrupt off, command 0x80) stops the frame interrupts. How a link recovers from that was UNKNOWN here; settled since by part 2 (§12, §14.7).
- INFERENCE: the CART INT pin is wired to the 8061 external interrupt input; every strategy examined services the CART from vector 4 and from nothing else (§2).
- UNKNOWN: whether the 8061 input is edge or level sensitive for a pulse of about 1 µs. Setting the pending bit on each event is the simplest model and is what the tools do.
- For P3M and other 8065 images: 8065 interrupts must exist first.

### 14.5 How a host tool or eec-bench command would talk to it

- **In-process host.** A host object stepped with emulated time, as `carthost` does: it feeds UART bytes at the CCR baud rate and, in CART mode, supplies the host's word for each receive slot (or nothing, which the CART turns into 0xFFFF) and records the ECU's word for each transmit slot. `tools/src/bin/carthost.rs` and its logs in `runs/` are a working reference and a regression oracle: a model in the emulator should reproduce `runs/carthost-X1L.txt` and `runs/carthost-ZA0.txt` when driven with the same host script.
- **eec-bench.** New commands would go in `emulator/src/session.rs`, so that eec-bench, the UI and the MCP server get them together. A possible set (names are proposals):
  - `dcl_handshake`: send Echo Module ID and Go CART at 2400, return the reply byte and the new CCR value.
  - `dcl_command`: send one block (frame-0 word, `FF 5F` enable, command token with its length nibble, parameter) and optionally a PID or DMR map in the following block; return the frames received as words with parity checked.
  - `dcl_read`: run N blocks and return the decoded data slots, e.g. PID values, with the PID table entry each one came from.
  - `dcl_log`: the wire log in the `carthost` format (time, block, baud, FLR, TCR, frame, slots).
  
  The host should compute the parity nibble (HWREF §16-7) so that a script gives only the 12-bit values. Everything runs on emulated time, so the existing command log and replay keep working.
- **External tools.** A bridge to a real scan tool or to babroval's or doncreat0r's host software would need a byte stream paced in real time and a half-duplex direction signal, which the emulator does not have today. That is a separate piece of work.

### 14.6 What is UNKNOWN for a model

- The CSR bits in CART mode, and the meaning of TVESR, RESR and SCR beyond HWREF's tables (no strategy examined reads them).
- What CCR bit 7 (software reset) clears, apart from allowing the UART/CART bit to change (HWREF §16-4.2.2).
- What a CPU read of nn29 (CCR) returns.
- Slot timing inside a frame (§14.3).
- Whether the INT pulse is seen as an edge or a level by the 8061.
- Which byte lane the CCR is on. The strategies store equal bytes, so a model that copies the high byte of a word store at nn28 to the CCR works with every image in the corpus either way.
- Which 81C62 design level a given module carries, so whether the FLR minimum of 8 applies.
- The electrical side (RS-485-class transceiver, bias, termination) and which modules have the transceiver and pins fitted.

### 14.7 What the model chose (branch `dcl-model`, 2026-11-20)

**Superseded in part (DCL part 2).** For the protocol (what the host sends in a frame with no frame number, the restart once command 25 stops, the error word, the pause and how the link comes back) `emulator/docs/plans/dcl.md` §3 and `resolved/` (with `resolved/verify.md` overriding the other reports) are current. The rows and bullets below that part 2 settled are updated to match; the CART register choices stand as written.

The model is `emulator/src/cart.rs` (the CART) and `emulator/src/dcl.rs` (the host end of the wire and a DCL client). It is off the bus unless a caller attaches it (`Bus::attach_cart(0x0900)`), so every run without it is unchanged. The proofs are `emulator/tests/dcl_*.rs`.

These points are settled by HWREF text read for the model (the first two were listed as UNKNOWN above):
- **Slot timing (§14.3).** FACT (HWREF §16-3.3.1): the CART copies the IW register to its transceiver in the second bit-cycle clock of the slot's dead bit, so a transmit word is taken at the start of its own slot. FACT (§16-3.3.2): a received word goes to the IW register at the end of the slot, and a start bit in slot bits 2-5 is a proper reception; a start bit later in the slot is still received but sets the RESR bit (Figure 16-12); a slot with no start bit at all sets its RESR bit and loads 0xFFFF. The model does this for a host that starts its word in bits 2-5 or not at all (a model choice, below). `carthost` instead read and wrote every slot at the end of the frame; with the strategies' handlers, which load every IW during the idle and sync slots, both give the same words (below).
- **Byte lane of the CCR (§14.6).** FACT (HWREF Figure 16-7 note 2): even address = bits 0-7, odd address = bits 8-15, and Table 16-2 puts the CCR at the odd address nn29. The model routes byte writes: a word store to nn28 drops its low byte (CSR, "not stored") and its high byte sets the CCR.
- **A reset into UART mode.** FACT (HWREF Figure 16-17, the box after "CCR <- 1XXX1XXX (UART MODE)": "UTB <- ^00, URB <- ^00, CSR b0 <- 0, CSR b1 <- 1, CSR b2 <- 1, CSR b4 <- 0, CSR b5 <- 0", with no GEN INT box after it; §16-4.2.4/§16-4.2.5: both buffers are "empty following a UART reset"). The model clears nn01 and nn03 to 0x00, sets transmit-empty and gives no INT pulse; INT comes only when receive-full or transmit-empty is set later. No strategy examined depends on it: X1L and ZA0 read nn03 only after CSR bit 0 is set and never read nn01.
- **The UART pause.** FACT (HWREF §16-4.3.3: "The port does not enter the pause mode until it detects the end of the data byte being transmitted or received"; Figure 16-17: the only PAUSE CHECK follows END OF MODE, and the idle loop checks only for a start bit and a loaded transmit buffer). In UART mode the model pauses at the end of the next character received or sent, so a pause requested while the line is idle lets one more character in. A reset with the pause bit pauses at once (FACT, same paragraph). The only such write in the corpus, X1L's CCR 0x40 (`40da`, `4108`), also turns the interrupt off, so the strategy sees nothing either way.

The choices for what stays UNKNOWN:

| UNKNOWN | Model's choice | Why |
|---|---|---|
| CSR bits in CART mode; TVESR, RESR, SCR | As HWREF Tables 16-5, Figures 16-7/16-8: bits 0-1 read 0; bit 2 is the mode latched at the last reset (Table 16-5: it "echos the state of the UART/CART Mode Select bit" and "is set when the port is in the UART mode"; the two differ only after a bit-3 write without the reset bit, below); bit 5 and the RESR bit set for a receive slot with no start bit; bit 4 and the TVESR bit set when the host drives a transmit slot; bit 3 never set; all cleared at the end of the next frame's sync slot. SCR reads the slot counter (0x0F between frames) | HWREF text; no strategy examined reads them |
| UART CSR bit 3 ("indeterminate") | Reads 0 | No strategy reads it |
| What a software reset clears (CCR bit 7) | FLR 0x0F, SC 0, TCR 0x8000, TVESR and RESR 0, CSR error bits 0, test mode off and TMCR 0, both UART buffers empty (transmit-empty set), characters in flight dropped. IW registers keep their contents, except that a reset into UART mode sets nn01 and nn03 to 0x00 (FACT, above). In CART mode the port goes straight to IW slot 0, so the first frame is 15 receive slots with no idle or sync slot (18.75 ms at 19200); the first interrupt comes at its end, and the idle and sync words follow it. With the pause bit in the reset command the port pauses at once and resumes with IW slot 0 | HWREF Table 16-6 for the registers; IWs are "indeterminate", so they are left alone. FACT (Figure 16-10: the CART-mode path joins the frame loop after "SC <- 00", below the sync box; §16-3.3: "Following a reset, CART operations become cyclic with the reception of data for time slots 0 thru E and the transmission of the frame's synchronization information"). Resuming with slot 0 after a paused reset is INFERENCE from the same entry point |
| CPU read of nn29 (CCR), nn2A, nn2B | 0xFF; test status nn3A-3D read 0 | HWREF: "an unpredictable value will be read"; no strategy reads them |
| Edge or level at the 8061 | Each INT pulse sets the external-interrupt pending bit once | Simplest; the pending bit latches |
| Which 81C62 design level (FLR minimum of 8) | Not enforced by default; `Cart::flr_bit3_fixed` turns on the first-level rule, and TMCR 0xA2 with CCR bit 5 then lifts it (§9) | Later levels accept every frame length the strategies write |
| A CPU or watchdog reset | Resets the CART as its hardware reset does (CCR 0x00: CART mode, 2400, interrupt off; a first frame of 15 receive slots, then free-running 17-slot all-receive frames) | Every handshake strategy writes the CCR with the reset bit at start-up, so it makes no difference there. DC/LUX0 write CCR 0x10 without the reset bit and rely on the hardware-reset state (CART mode, 2400), which this choice also gives them after a watchdog reset |
| Oscillator start-up (~100 ms after power-up, HWREF §16-3.2.3) | Not modelled | How ENA is driven is UNKNOWN |
| A CCR bit-3 change without the reset bit | The mode stays as it is, and CSR bit 2 (and in UART mode bits 0-1) report that mode | HWREF says both "Any state change of this bit should be accompanied with a reset" (Table 16-3) and that the port is a UART "until the occurrence of either a hardware reset or a state change of the CCR bit 3" (§16-4.3), and does not say what the port then does. The only such write in the corpus, 0x40 from command 80 in X1L's UART branch (`40da`, `4108`), also turns the interrupt off and pauses the port, so the link stops either way |
| When a new baud takes effect | At the next slot or character boundary | Not stated |
| An FLR written below the slot already reached | The frame ends after slot E | The comparator never matches; not stated |
| Pause (CCR bit 6) in CART mode | Checked at the end of the idle slot, the sync slot and each IW slot (in UART mode at the end of each character only, FACT above); clearing the bit resumes with the next slot. When the pause comes in the last IW slot of a frame, the end-of-frame steps (SC 0x0F, TCR 0x8000, interrupt) run first and the port resumes with the idle slot | A simplification of the dead-bit rules of HWREF §16-3.3.5, which says a port pausing at the end of the last slot does so "after an end-of-frame interrupt has been generated" and resumes "with the dead bit of the next slot" |
| What the host sends in a frame whose IW0 does not arrive | Part 1: nothing (now `Numberless::Silent`). Part 2: by default the words of frame N + 1 (N = the last frame number seen), without counting the frame (`Numberless::Hold`, `dcl.md` §3.2). When the strategy services the CART late, the CART resets the TCR to 0x8000 and IW0 is a receive slot, so that frame comes with no frame number | UNKNOWN what a real tester does (host side; the hold rule is INFERENCE). Given the host's word, what the strategy does is FACT: with the hold rule X1L and ZA0 complete KOEO in every case run, with the silent host they restart (`dcl.md` §3.2; `tests/dcl_link.rs`, `tests/dcl_session.rs`) |
| A host start bit late in a receive slot (bits 6 and on) | Not modelled: the host either starts its word in slot bits 2-5 or leaves the slot silent; a word armed after bit 6 is not sent in that slot | An ideal host; HWREF Figure 16-12 receives a late start bit and sets the RESR bit |
| UART characters sent while the CART is in CART mode | Dropped whole (`LostReason::CartMode`); the strategy sees nothing | Figure 16-12 would take a start bit in a receive slot as slot data; the model does not decode a character as a slot word. DZA1, which starts in CART mode, gets no Echo Module ID either way |
| TMCR bits 0, 2, 3 (76,800 baud, 12-bit words, test node write) | Stored, no effect | No strategy sets them (X1L writes 0xA2) |
| Electrical side, RS-485 timing | An ideal wire. The host never starts a UART character while the CART sends one; a host at another baud is not received (a receive slot counts as silent) and sees garbled data | Half-duplex host behaviour; real adapters need direction control (§14.5) |
| How the link recovers from command 80 | Nothing beyond the pause itself is needed: the strategy's code does the rest | FACT (`resolved/commands.md` §5, `dcl.md` §3.1): only the strategy's init brings the link back, through a power-on or the self-test line while a request starts a self-test; the model runs that code |
| 8065 images (page 0F) | The page is a parameter, but the 8065 bus path does not route to the CART | The 8065 core takes no interrupts |

What the model's runs show (FACT, emulated runs, engine stopped, default inputs; `emulator/tests/dcl_link.rs`, `dcl_strategies.rs`, `dcl_catalogue.rs`):
- With carthost's host script driven through the CART model and the client, every frame line of `runs/carthost-X1L.txt` (blocks 0-22), `runs/carthost-X1L-map4.txt` and `runs/carthost-ZA0.txt` (blocks 0-22) comes out the same: baud, FLR, TCR, frame number and every slot word, including the PID values and the fault codes 15 (X1L) and 512 (ZA0). DC with 0x95C6 = 1 gives the frames of `runs/carthost-DC.txt` from its second block on.
- All 57 DCL-on images of `scan.tsv` talk to the model: the 56 handshake images answer Echo Module ID with 0x01 and send frames 0-F at 19200 (34 images) or 9600 (22 images) after Go CART; DZA1 sends frames at 2400 from start-up and takes no UART characters. The six DC/LUX0 images never write the CCR. A9L never accesses a CART register: its instruction trace, RAM and outputs are the same with and without the model.
- Status bytes (IW1 of frames 4-B) and data slots go out only in a block that follows a block with valid command words. FACT (X1L `4209-420d`): the command dispatch, and the status routine `444d` it pushes, run only when bit 0 of the latched frame-0 word is set, and the default block that replaces a silent block has that word at 0; `41b1-41bb` separately suppresses the data slots unless the frame-1 word was 0xFFF. So the first command after silence shows no echo; the client sends each command in two blocks.
- The first frame after Go CART is the reset frame: 15 receive slots (FLR 0x0F, TCR 0x8000) and no idle or sync slot, 18.75 ms at 19200; the strategy's first interrupt comes at its end.
- KOEO over DCL (command 25 sent in every block, length nibble 4): ZA0 sends the words of its list at 0x72A (159 121 334 539 552 553 556 564 563) after about 5 s, and AHACB HOG0 the 17 words of its list at 0x380. X1L after command 81 to 2400 baud fills its list at 0x382 (22 26 23 79 85 87) and sends it in every block; the codes read over DCL equal the list in RAM (`dcl_link.rs`, `self_test_over_dcl`). Command 25 sends list entry f in IW(nibble) of frame f and entry f+16 in IW(nibble-1) (FACT: X1L `44cc-44fa`, ZA0 `5c84-5cd6`, AHACA `5083-50d5`), so the client decodes the codes column by column and a list of more than 16 comes back in RAM order (`koeo_codes_come_back_in_list_order`). Command 26 differs: ZA0 `5ce7-5d5b` sends two consecutive codes per frame, so `read_faults` returns wire order.
- KOEO at 19200 straight after Go CART depends on the host model, not only on the strategy (`dcl_link.rs`, `koeo_at_19200_depends_on_how_the_host_arms_its_words`):
  - FACT (code and a traced run): the self-test routine (X1L `2d88`) calls an ALU and RAM test that runs with interrupts off (X1L `375f-38aa`: 16.3 ms in the run; C3P1 `82f7-844a`: 16.3 ms). The CART interrupt waits (X1L 14.3 ms, C3P1 9.7 ms). On X1L the frame-end handler misses a frame and the next frames go out with the reset TCR, IW0 a receive slot (FACT, traced). INFERENCE: the same on C3P1, whose frames in that window were not logged.
  - With the silent host (part 1's client host, frame-0-3 words armed only after IW0; now `Numberless::Silent`), nothing goes out in IW1 of those frames, the block's command words fail, and the next block runs the default command 00. FACT (X1L code): the CART handler clears R49 bit 3 (`41a0`) and, in the same handler, the dispatch (`41af: scall 4209`) sets it again for command 25 (`4470`); the background copies it to Re7 bit 1 (`5a18-5a21`); at the end of the self-test (`2db3`, R2a bit 6) the branch `22e3-22f7` re-initialises (`390c-3915`: `di`, SP = 0x08C6, `call 2032`; RAM cleared, CCR 0x98) when Re7 bit 1 is clear. So X1L restarts when the self-test ends without command 25 latched. The CART goes back to UART mode, the client returns `DclError::ModuleRestarted`, and the handshake works again. LHBL0 C3P1 (19200 group) does the same with both length nibbles; whether it takes the same branch is decided by its code and not traced (only its RAM test window and the return to UART mode were observed; `dcl.md` §3.3).
  - With a host that arms its words when the sync word ends (for the frame number after the last one seen), X1L keeps command 25 latched (FACT, traced), and X1L and C3P1 do not restart and send their codes for the 10 s the test runs (FACT, test). INFERENCE: C3P1 keeps 25 latched the same way.
  - With doncreat0r's token `25 3E` (nibble E) and the client's host, X1L sends its list and C3P1 still restarts.
  - Exploratory runs not kept as tests: GSALI M2Y (19200 group) returns its codes with the client's host straight after Go CART; earlier sessions saw X1L send its list at 4800 and at 19200 when command 25 started 4.6 s after power-up, and restart at 9600.
  - Settled since by part 2 (`emulator/docs/plans/dcl.md` §3): the session's hold host (the words of frame N + 1, the frame not counted) completes KOEO at 19200 in every boot phase run on X1L and on ZA0 with its self-test line open, and at every other rate (FACT, model runs, `dcl.md` §3.2). What a real tester sends in a frame with no IW0 is host side and not in any source; the hold rule is INFERENCE (`dcl.md` §3.4). Whether a module restarts for a given host word is FACT from the runs (`dcl.md` §3.2).
- The same session run twice gives the same words, RAM and counters; a machine cloned mid-frame runs on identically.

For later work: an attached CART queues its wire events for the host (at most 65,536, oldest dropped and counted); a caller that attaches one should drain them (`DclHost::service`), or every snapshot carries the queue. `README.md` and `window-scan.md` in this folder are dated reports of the scan and still describe the emulator before the model.

Still UNKNOWN after the model: everything in §14.6 marked as a choice above; what a real tester sends in a frame with no IW0 (host side); nothing here has been compared with a module on a bench. Settled since by part 2 (FACT): the meaning of every error-word bit (`resolved/commands.md` §7, the `[dcl.error_bits]` of the X1L and CBAZA ledgers), and what X1L and ZA0 do after KOEO at 19200 for each host word (`dcl.md` §3.1-§3.2).
