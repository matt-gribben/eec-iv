# DCL commands, X1L and ZA0: every command code, 46, UART 05, pause (80), frame-1 0xFFF, the error word

Key: `commands`. Branch `dcl-2` at `5131def`, run in a detached worktree (removed afterwards).
Labels: FACT (listing line, ROM byte, run log), INFERENCE, UNKNOWN, CONFLICT.

Evidence lives next to this file:

- Listings in `commands/`:
  - `x1l-raw.lst`, `za0-raw.lst`: whole image, linear decode. `?` marks lines the code walk did not reach.
  - `x1l-full.lst`, `za0-full.lst`: reached code only.
  - `x1l-4059-45a0.lst`, `za0-57d7-5de0.lst`: the DCL code.
- Harness: `commands/dclprobe.rs`, an emulator example over `Cpu` + `Dcl`.
  - It steps the CPU itself. After every instruction it logs each change to a watched RAM byte, with the PC of the instruction (`W t pc~XXXX [addr] old -> new`), and it logs CCR changes.
  - The host words go out exactly as given, so bad-parity words can be sent (`DclHost::frame_number`, dcl.rs 594-617).
- Run logs: `commands/runs/*.txt`. File names are cited below.

Images: `eec-iv/openeec-X1L/X1L.bin`, `eec-iv/eecanalyzer/CBAZA/ZA0.BIN`. Engine stopped, default inputs, CART at page 09.

**ZA0 run conditions.** With the bench default (A/D counts 512 on every channel), ZA0 reads its self-test line as a request from 0.21 s: R2a bit 6 is set at `4134` (`boot2a-ZA0.txt`, §5). So every ZA0 scenario was run twice:
- default inputs: `*-ZA0.txt`;
- STI open, with A/D channel 11 = 1023 counts from power-on: `*-ZA0-stiopen.txt`, harness env `DCL_AD11=1023`.

The results are identical for `errword`, `frame0`, `frame1`, `all`, `c43`, `c80`, `c80u` and `c81`. Where the two differ, the text says so (`c46`, `u05`).

**Watch method.** The write-watch logs value changes only, so a store of the same value is not seen. The writer sets below are therefore from the code (byte search plus listing). The runs confirm that every writer that changed a value is in that set.

RAM map used below (FACT):
- X1L R7a = 0x580 (`2171`), and the short offsets are signed. So `[R7a+a8]` = 0x528, `+a0` = 0x520, `+a2` = 0x522, `+a4` = 0x524, `+a5` = 0x525, `+a6` = 0x526, `+aa` = 0x52A, `+ac` = 0x52C, `+96` = 0x516, `+9c` = 0x51C.
- ZA0 R76 = 0x380 (`218a`): error word 0x3CE, latched words 0x3C6-0x3CD, command 0x3CA, execute address 0x3D0, DMR base 0x3D2, baud byte 0x3D4.
- ZA0 R7c = 0x680 and R7e = 0x8CE (`2196`, `219a`).

---

## 1. The command block every command rides on (frames 0-3, IW1)

| Word | X1L / ZA0 RAM | What the ROM does with it | Label, evidence |
|---|---|---|---|
| Frame 0 | 0x520 / 0x3C6 | Only bit 0 is read: the dispatch and the status routine run only if it is set (X1L `4209-420d`, ZA0 `59e3-59e7`). No other reader (`grep R7a+a0` finds only `4209`). | FACT. Run `frame0-*.txt`, both strategies: 0x001, 0x003, 0xFFF and 0x101 give the echoes; 0x000 and 0x002 give no status bytes at all |
| Frame 1 | 0x522 / 0x3C8 | Compared with 0x0FFF as a whole word (X1L `41b1-41bb`, ZA0 `599e-59a8`). If it is not equal, `TCR &= 3`: only IW0 and IW1 are transmitted, so no data slots go out. No other reader: `[R7a+a2]`/`a3` occur only at `41b1`, and `[R76+48]`/`49` only at `599e` (raw listings). ZA0's wrap loop (`58c6`) reads the same word through a pointer, for the 46 silent-block count (below). | FACT. Run `frame1-*.txt`, both: 0xFFF gives TCR 000d/000f and 16 frames with data. 0x000, 0xFFE, 0x7FF and 0x0FF give TCR 0001/0003 and no data slots, but the status bytes and echoes still go out. 0xFFF with bad parity, or a silent slot, gives no echo at all (the default block below) |
| Frame 2 | 0x524 code, 0x525 nibble / 0x3CA, 0x3CB | Code = the dispatch key. Nibble = frame length − 1 (FLR = nibble + 1, X1L `41cb-41e2`). The word is stored with its parity nibble cleared (`417e`). | FACT (research §6-7) |
| Frame 3 | 0x526 / 0x3CC | Read by command 81 (low byte only, unmasked, `451b`) and by 22/27 (all 12 bits, DMR base = value << 4, `4385-438c`). Every other command ignores it. | FACT. Run `c81-*.txt`: parameter 0x103 acts as 0x03 |
| Frames C-F, IW1 | - | Receive slots that no code reads: only frames 0-3 store IW1 (`4167-416a`). | FACT |

**Default block (X1L `412e-4150`, ZA0 `58f7-591a`).** If any of the four words failed parity, error bit 12 is set. A silent slot reads 0xFFFF and fails the check. At the block wrap bit 12 is then cleared, and the four words are replaced by: frame 0 = 0, frame 1 = 0, code 0, nibble = cal byte, parameter 0. The cal byte is `[Rf6+9]` in X1L, which is 1. Frame 0 = 0 means nothing is dispatched in the next block.

**Why 0xFFF.**
- FACT: the ROM requires exactly 0xFFF with valid parity, which is `FF 5F` on the wire.
- INFERENCE: it is a key with all twelve data bits set. A silent slot (0xFFFF) can never pass for it, because a silent slot fails parity and brings in the default block, whose frame-1 word is 0.
- Ford's intent stays UNKNOWN. It is outside the ROM and decides nothing.

**ZA0 extra (FACT, `58be-58ea`).** At every wrap ZA0 counts consecutive blocks in which all four latched words are 0x0FFF:
- The counter is 0x64F and its limit is cal `[Rfe+21]`, ROM 0xFDAB = 0x0F.
- A block in which any word is not 0x0FFF resets the counter.
- At 15 blocks it clears 0x64E, the command-46 arm byte (§3).
- Silent slots count, because a silent slot is stored as 0x0FFF once its high nibble is masked.
- Run `c46-ZA0.txt`: the counter goes 0x0e → 0x10 and 0x64E goes 0xB2 → 0x00.

---

## 2. Every command code (17-entry table: X1L 0x452D, ZA0 0x5D6E)

When a command runs (FACT, X1L `4123-412c`, `41a3-41af`):
- A code with bit 5 set (0x2x) runs in every frame interrupt.
- Every other code runs in every interrupt except the one for frame 0.
- A code with bit 6 set (0x4x) also runs at the wrap, with the old command.

The handler's slot index R34 is the number of the frame that just ended, so a 0x4x command stores what the host sent in that frame. Commands 21-27 fill the frame being built (R9d). Each handler returns through the status routine (X1L `444d`, ZA0 `5c41`), except 80 and 81, which pop that return.

**A command sent in block N runs in block N+1, and it reads that block's data slots.** This decides 43, 45 and 46 (§3, §4): the host must keep sending the data in the block the command runs in.

| Code | X1L / ZA0 handler | Arguments (host → ECU) | What it does (FACT, code) | Reply (ECU → host) | Run |
|---|---|---|---|---|---|
| 01 | 4348 / 5b28 | none | error word &= 0x1000 | status bytes only | `errword-*`: 0x8C0F, 0x0020, 0x0040, 0x0010 and 0x4000 all go to 0000 |
| 02 | 4330 / 5b10 | none | zeroes ceil(0x24/8) = 5 bytes at 0x07C0, the stored-code bitmap the 26 list builder reads (X1L `2546-256d`: 36 bits, code numbers from 0x2299+i). ZA0: ceil(0x3E/8) = 8 bytes at 0x0863, read by `2e06` (62 bits, codes from 0x2AE8) | status only | `all-*`: 26 still reports 15 / 512. FACT why: the list builder (X1L `2528-253d`, ZA0 `2e0e-2e17`) emits only 15 (ZA0 512) whenever Rde bit 6 is set, and that flag is set by the Keep-Alive Memory signature check (X1L `3b97-3bc2`, ZA0 `5258-5270`), which fails on every cold start of the model. With the flag clear, the list is 11 (ZA0 111) followed by the bitmap codes |
| 03 | 446a / 5c5e | none | bare `ret` | status bytes (frames 4-B) | every run |
| 21 | 4241 / 5a1b | data slots none. Needs the PID map (41) and frame-1 0xFFF | per data slot: PID number from the map row of the frame being built → PID table → RAM byte or word, shifted, 12 bits + parity. PID 0 is skipped and its slot left silent. ZA0 uses only map entries with high-byte bit 3 set (`5a27`) | IW2..IW(nibble) = values, TCR bits set | `dcl_link.rs` (every value equals its RAM) |
| 22 | 4380 / 5b6c | frame-3 parameter = DMR base >> 4 (12 bits) | frame 0: base = parameter << 4, stored at 0x52C (ZA0 0x3D2). Per slot: byte at base + offset from the DMR map row (X1L: a byte offset, 0 = skip. ZA0: map entries with bit 3 clear, an 11-bit offset, `5b8c-5b8f`) | byte values in the data slots. Status frames 8/9 = base | `all-*`: dmr 0x0200 after parameter 0x020 |
| 23 | 436a / 5b49 | none | sends the PID map row back. Sets every data-slot TCR bit (`437b orw R3c,7ffc`). ZA0: PID entries only (bit 3) | map bytes with parity (X1L marker nibble 0, ZA0 8) | `all-*` |
| 24 | 4364 / 5b44 | none | the same for the DMR map (ZA0: entries with bit 3 clear) | map | `all-*` |
| 25 | 4470 / 5c5f | none | sets the self-test request (X1L R49 bit 3, ZA0 R4e bit 1), which the background ORs with STI (X1L `5a18-5a21`). Then the code-list path of 26, with the list at 0x382 (ZA0: words at 0x72A) | codes in IW(nibble) and IW(nibble−1) | owned by the KOEO key. See CONFLICT in §8 |
| 26 | 446b / 5ce7 | none | requests the code list (R49 bit 4). Once the background builds it (`22c3-22ce` sets R49 bit 2), it sends from frame 0, one byte per frame in IW(nibble) and the byte 16 on in IW(nibble−1). Sets error bit 14 (`44b1`) | codes | `errword-*`: bit 14 set in the second 26 block |
| 27 | 4526 / 5d67 | parameter as 22 | 22, then 21, in the same frame (X1L `4526 call 4380; call 4241`). X1L has two maps, so a PID entry overwrites a DMR entry in the same slot. ZA0's shared map takes each slot from one table by the bit-3 marker | mixed values | `all-*` |
| 41 | 42a8 / 5a81 | IW2..IW(nibble): map words | stores the low byte (ZA0: the whole word) of each data slot of frame R34 in that frame's row. X1L 13 bytes per row (0x618); ZA0 6 words (0x650). A silent slot stores 0. A parity failure stores 0 and sets error bit 5 | status only | `errword-*`: bit 5 (0x0020) |
| 42 | 429f / 5a7c | the same | the same for the DMR map (X1L 0x548; ZA0 the same shared map at 0x650). Parity failure: error bit 6 | status only | `errword-*`: bit 6 (0x0040) |
| 43 | 43b7 / 5bab | per frame: IW2 address low, IW3 address high, IW4..IW13 up to 10 data bytes (0xFFFF = skip; the address still advances), IW14 = XOR check word. Needs nibble E | memory write, in every frame (0x4x also at the wrap). Bytes are stored before the check (`43f1`). Errors: bit 0 address-low parity, bit 1 address-high parity, bit 2 data-byte or check-word parity, bit 3 XOR mismatch | status only | `errword-*`: each bit separately. `c43-*`: 9 bytes written at 0x06E0 |
| 45 | 440d / 5c01 | frame 0 only: IW2 address low, IW3 address high, IW4 = low XOR high | latches the execute address at 0x52A (ZA0 0x3D0). A parity failure on any of the three words sets bit 10, an XOR mismatch sets bit 11, and either stores address 0 | status only | `errword-*`: bits 10 and 11. `c43-*`: the code ran (§4) |
| 46 | 42c7 / 5aa0 | frames 0-C: IW2 = a 10-bit value (13 values, one per frame) | stores (value & 0x3FF) \| 0xA400 at 0x52E + 2×frame (ZA0 0x710). A silent or failed word stores 0, and a failure sets bit 4. ZA0 also sets the arm byte 0x64E = 0xB2 | status only | §3 |
| 80 | 4232 / 5a0c | none | CCR ← 0x40 (pause, interrupt off). Pops both returns and leaves the interrupt at `41f1`, so no TCR, FLR or CCR write for that frame | none. The link stops | §5 |
| 81 | 451b / 5d5c | frame-3 parameter low byte = new CCR bits | baud byte (0x516 / 0x3D4) ← the byte, unmasked. Pops the status return, so that frame has no status byte. The same interrupt writes CCR 0x10 \| byte (`41be-41dd`), so the rate changes from the next frame | none in that block | `c81-*.txt`, §6 |

Status bytes, frames 4-B (FACT for both; ZA0 is no longer an INFERENCE):

| Frame | X1L table 0x4560 | ZA0 table 0x5DA2 | Meaning |
|---|---|---|---|
| 4 | 0x524 | 0x3CA | the command now executing |
| 5 | 0x51C | 0x3C2 = 0x3BE + 2×2 | the frame-2 word received in this block |
| 6, 7 | 0x528, 0x529 | 0x3CE, 0x3CF = [R76+4e] | the error word (§7) |
| 8, 9 | 0x52C, 0x52D | 0x3D2, 0x3D3 = [R76+52] | the DMR base |
| A, B | 0x200A, 0x200B | 0x200A, 0x200B | ROM bytes |

ZA0's mapping is FACT from the latch copy at `591d-592e` (0x3BE → 0x3C6) and the dispatch read of `[R76+4a]` = 0x3CA at `5990`. The ZA0 runs (`all-ZA0`) echo the executing and received command in frames 4 and 5.

UART phase commands (2400 8N2; X1L `40bc-40fa`, ZA0 `583e-5893`, FACT):
- The address byte must be 0x01. The check byte = XOR of the five bytes before it. Any other message resets the counter and rewrites CCR 0x18.
- X1L accepts 0x82, 0x80 and 0x04. ZA0 accepts 0x82, 0x80, **0x05** and 0x04.
- The parameters are ignored by 0x82, 0x80 and 0x04.

---

## 3. Command 46: A/D input override

**FACT (code).**
- Handler: see §2.
- Consumer: background task X1L `6e22-6e4f` (task table entries at `21ec`, `223c` and `2262`; ZA0 `8c29-8c5f`, entries at `22c6`, `2318` and `2342`). The ZA0 execute task `8c60` sits at `22da`, `232e` and `2356`. It runs if DCL is enabled (R49 bit 1; ZA0 R4e bit 4) **and error-word bit 4 is clear** (`6e25-6e29`, ZA0 `8c35-8c39`).
- ZA0 adds a third condition: arm byte 0x64E == 0xB2 (`8c2c-8c33`).
- For each of the 13 entries whose high byte & 0xFC == 0xA4, it does `RAM[dest[i]] = entry << 6`. That is the 10-bit value left-justified, the format of an A/D result word.
- Destinations come from ROM:
  - X1L 0x4580: 0x112, 0x110, 0x118, 0x11A, 0x114, 0x10A, -, 0x10C, -, 0x11E, 0x10E, -, - (`-` = 0x0000, which writes R0 and has no effect).
  - ZA0 0x5DC2: 0x10E, 0x10C, 0x114, 0x116, 0x110, 0x106, 0x112, 0x108, -, 0x11A, 0x10A, -, -.
  - These are the A/D result words. The X1L PID table entries 05-0B read 0x112, 0x110, 0x114, 0x118, 0x11E and 0x10E.
- Gating at Go CART: Go CART sets the error word to 0xBC1F, which has bit 4 set. **Overrides therefore do nothing until the host sends command 01.**

**FACT (runs `c46-X1L.txt`, `c46-ZA0.txt`, `ovr-*.txt`).**
- Before 01: the table fills (a500, a511, ...), but the destination RAM stays at the A/D values (0x8000).
- After 01: the background writes `v << 6` into 0x110-0x11E (watch: `pc~6e49` after every A/D update at `pc~3ae3`), every pass, about every 7 ms.
- `ovr-X1L.txt`: streaming 0x040 against 0x3C0 changes 112 RAM bytes downstream, for example 0x366 (the RAM PID 0x11 reads), 0x0310-0x0317 and 0x0434. So the strategy's own computations take the override.
- **The override lasts only while the host keeps streaming.** In the block after the last block that carries 46 data, 46 still runs, finds IW2 silent, and writes 0 to every entry (`42f0`). The table cleared within 0.5 s in both runs.
- One bad-parity word sets bit 4, which stops every override until the next 01 (`c46-*`: err 1010).
- ZA0's arm byte is cleared after 15 host-silent blocks (§1). The run shows 0x64E going to 00 at counter 0x10.
- ZA0 entry 2 overrides 0x114, which is ZA0's STI sense input (§5). Two runs show it:
  - `ovr-ZA0.txt` (default inputs, request present): an override of 0x3C0 withdrew the request and restarted the module.
  - `c46-ZA0-stiopen.txt` (STI open): an override of 0x122 made a request. When the stream stopped, the request was withdrawn and the module restarted: CCR 0x18 and error word 0xBC1F.
  - So on ZA0, command 46 can start and end the self-test sequence by itself.

**INFERENCE:** the name "input override / sensor substitution". It is Ford's term-level meaning and outside the ROM.

---

## 4. Commands 43 + 45: load and run code in RAM (with the error-word lock)

FACT, from runs `c43-X1L.txt` and `c43-ZA0.txt`.

**What the run does.**
- 43 wrote `b1 5a 30 c7 01 f8 06 30 f0` at 0x06E0. That is `ldb R30,5a; stb R30,[6f8]; ret`.
- 45 latched 0x06E0.
- Background `6e50-6e8a` (task table `2202`, `224c`, `2274`; ZA0 `8c60-8c95`) then:
  - if `error & 0x8C0F` == 0 and the address is not 0: EER (0x091F) ← 0xAA, call the address, EER ← 0;
  - otherwise: address ← 0 and error |= 0x8C0F, inside di/ei on ZA0.

That the call repeats on every background pass while the address is set is from the code alone: `6e8a` does not clear the address. The run shows only the first store, because the watch sees value changes only.

**Order of events.**
- Before 01, the address was cleared 1.6 ms after it was latched (`pc~6e79`). The 0xBC1F that Go CART leaves holds the lock.
- After 01, the code ran from RAM: `pc~06e3 [06f8] 00 -> 5a`.
- The block after the last 45 block ran 45 again with IW2 silent. That set bit 10, the address went to 0, and the background set 0x8C0F (`pc~6e81`). The lock then holds until the next 01.
- The latched address is called on every background pass while it is set.

---

## 5. Command 80 (pause) and how the link comes back

**FACT (code).** Every CCR write in either image (raw listings plus a byte search for operand `28 09`; the other hits at X1L 7615 and ZA0 9767 are bit tests on R28, not CART accesses):

| X1L | ZA0 | Value | Can it run while CCR = 0x40 (interrupt off)? |
|---|---|---|---|
| 2152 (in init 2032) | 216a | 0x98, or 0x90 when the start-in-CART flag R49 bit 0 is set (`2147-214e`) | Yes, but only through init 2032 (below) |
| 4108 (UART branch of the external interrupt) | 58a1 | 0x18 / 0x93 / 0x40 | No: needs a CART interrupt |
| 41dd (CART branch, every frame) | 59bc | 0x10 \| baud (\| 0x20) | No |
| 4236 (command 80) | 5a10 | 0x40 | No |

With CCR bit 4 clear the CART raises no interrupt, so nothing on the wire reaches a handler. No background code watches the link (raw-listing grep):
- X1L reads R49 bits 0-1 only at `2136`, `214b`, `4059`, `4066`, `6e22` and `6e50`;
- ZA0 reads R4e bits 3-4 only at `214e`, `2163`, `57d7`, `57e4`, `8c29` and `8c60`;
- none of these rewrites the CCR.

**Only init 2032 brings the link back.**

Init is entered from:
1. the reset vector (`2000 → 21b0 → 21b6 scall 2032`);
2. `390c` (di, SP = 0x08C6, `call 308d`, `call 2032`), reached from `22f7` and `36d9`.

ZA0's re-init is `50ca-50d5`, entered from `2b9e`.

**FACT (runs).**
- `c80-X1L.txt`, `c80-ZA0.txt` (from CART mode):
  - CCR ← 40, interrupts stop at 57, frames stop at 34;
  - 5 s idle, then Echo Module ID and Go CART at 2400, then words armed at 19200, 9600, 4800 and 2400: CCR stays 0x40, no reply, no interrupt.
- `c80u-*.txt` (UART-mode message `01 80 00 00 00 81`): CCR 0x40 at 2.05 s; afterwards the same, with no reply.
- `sti-X1L.txt`, `c80-X1L.txt`:
  - X1L: STI = HSI3. `3fbe-3ff7` builds Rc8 = Rb ^ 8, debounced, and `5a1e` reads Rc8 bit 3.
  - Ground HSI3 for 1 s, then release. Path traced: `2cfe` (clears 0x7C0-0x7E9), `22f7`, `390c`, `2032`, then CCR 0x98 9-15 ms after the release.
  - `22e3-22f7`: self-test mode is on (R2a bit 6, set while STI was grounded) and the request bit Re7 bit 1 has gone clear.
  - `dcl_handshake` then works again (echo 1, 19200, 03 echoed, error word 0xAC1F).
- `sti-ZA0-stiopen.txt`, `adsweep-ZA0.txt`, `sti-ZA0.txt`:
  - ZA0: STI is the A/D result at 0x114, from A/D channel 11 (the run: ch 11 = 0 counts → [0114] = 0000; 1023 → ffc0).
  - It is classified at `7988-79a8` with thresholds 0x6B00, 0x8BC0 and 0xD600, which are 428, 559 and 856 counts. A result below 0x8BC0 is a request (`7791-7798` → Ree bit 7).
  - Full cycle, booted with STI open: pause; ch 11 = 0 for 1 s (R2a becomes 0x44); ch 11 = 1023. The path traced is `2b87 → 2b95 → 2b98 → 2b9e → 50ca → 2032`, 5 ms after the release, then CCR 0x98 and UART mode.
  - With the default 512 counts, raising ch 11 alone does the same (`adsweep`).
  - HSI3 has no effect on ZA0 (`c80-ZA0*.txt`).
- On the way, the release path clears the stored codes when Rdc bit 3 or R2b bit 2 is set:
  - X1L `22ee-22f4 → 2cfe` clears 0x7C0-0x7E9 (it did, in `sti-X1L.txt`);
  - ZA0 `2b95-2b9b → 4079` clears 0x863-0x8AA (it did with default inputs, and not in the STI-open run).
  - INFERENCE: this is Ford's "remove the jumper during code output to clear codes".
- `reset` (power-on) recovers both, as the existing tests show.

**Answer.**
- FACT: no host action on the DCL wire resumes a paused link.
- FACT: the link comes back only through a module re-initialisation:
  - power-on or CPU reset;
  - the self-test line taken to request and then released: X1L HSI3 low then high; ZA0 the ch 11 / 0x114 input below 0x8BC0 then above it.
  - On ZA0, a 46 override of 0x114 does the same while the link is still up.
- INFERENCE: a real tester would cycle the key, or toggle STI, which sits on the same self-test connector.

**Note on ZA0's bench default.** With the default A/D input of 512 counts (below 559), ZA0's 0x114 reads as a request from 0.21 s: R2a bit 6 is set by `4134` in `boot2a-ZA0.txt`.

---

## 6. Command 81 inputs the handler accepts

FACT, from runs `c81-*.txt`. The parameter low byte becomes the CCR low bits with nothing masked off:

| Parameter | Result |
|---|---|
| 0x00-0x03 | 2400 / 4800 / 9600 / 19200 |
| 0x04 | CCR bit 2, no effect; 2400 |
| 0x08 | UART bit without reset. The model keeps CART mode, which is the model's choice; 2400 |
| 0x40 | Pause: the link stops exactly as with 80 |
| 0x80 | A software reset on every frame: about 900 resets in 3 s and no usable frames |
| 0xC3 | Reset + pause: stops |
| 0x103 | The high nibble is ignored; 19200 |

`dcl_baud` already masks the parameter to bits 0-1, and `dcl_command` refuses 81. Keep both.

---

## 7. The DCL error/status word: every bit

Location: X1L 0x528, ZA0 0x3CE.

Every writer (byte search for the operand bytes `7a a8`/`7a a9` and `76 4e`/`76 4f`, plus raw listings) is:
- start-up `2143` / `215b` (0xBC1F, only when DCL is enabled);
- Go CART `40f6` / `588f` (0xBC1F);
- wrap clear of bit 12 `4138` / `5901`;
- 01 `4350` / `5b30`;
- the bit setter `435f` / `5b3f` (OR of 1 << R35);
- bit-14 clear `44a4` / `5c7f`, `5cf9`;
- lock `6e81` / `8c90`.

The runtime write-watch over all the `errword` runs saw only `4138`, `4350`, `435f` and `6e81` (ZA0 `5901`, `5b30`, `5b3f`, `8c90`). Every one is in the static set.

Readers:
- `412e` (bit 12);
- `449d-44a0` (and-mask);
- `6e25` (bit 4);
- `6e54` (mask 0x8C0F);
- 01 and the setter (read-modify-write);
- the status table, to the host in frames 6/7.

Readers come from the static listing only, so a reader through a computed pointer cannot be excluded. No computed pointer to 0x528 was found.

Run evidence is `errword-X1L.txt` and `errword-ZA0.txt` unless another file is named.

| Bit | Set by | Cleared by | Read by (ROM) | Run |
|---|---|---|---|---|
| 0 | 43: address-low word parity (`43c4-43c8`, R35 = 0) | 01 | lock mask 0x8C0F | 0x01 → 0x8C0F |
| 1 | 43: address-high parity (`43d0`, R35 = 1) | 01 | lock mask | 0x02 → 0x8C0F |
| 2 | 43: data byte or check-word parity (`43e2`, `43ff`, R35 = 2) | 01 | lock mask | 0x04 → 0x8C0F |
| 3 | 43: XOR mismatch (`4408`, R35 = 3) | 01 | lock mask | 0x08 → 0x8C0F |
| 4 | 46: IW2 parity (`42e1`) | 01 | `6e25`: 46 overrides off while set | 0x0010; overrides stopped (`c46-*`) |
| 5 | 41: map-word parity (`42a8`) | 01 | none (host only) | 0x0020 |
| 6 | 42: map-word parity (`429f`) | 01 | none (host only) | 0x0040 |
| 7, 8, 9 | never (no R35 value 7-9; 0xBC1F leaves them 0) | - | none | never seen |
| 10 | 45: parity of an address or check word (`4411`, R35 = 0xA) | 01 | lock mask | 0x0400 → 0x8C0F |
| 11 | 45: XOR mismatch (`4443`) | 01 | lock mask | 0x0800 → 0x8C0F |
| 12 | any frame 0-3 IW1 parity failure or silent slot (`4174`, R35 = 0xC) | at the wrap that installs the default block (`4135`); 01 keeps it | `412e`: replace this block with the default block | set and cleared in every silent block; the host sees it in frames 6/7 of a silent block that follows a valid one (`50 F0` = bits 12 and 14) |
| 13 | only start-up and Go CART (0xBC1F) | 01 | none | first status after Go CART shows 0xAC1F |
| 14 | 25/26 while a code list is being sent (`44b1`; ZA0 `5c8c`, `5cfe`) | 25/26 finding no list ready (`449d-44a4`); 01 | none | 0x4000 from the second 26 block; stays after 26 stops |
| 15 | start-up, Go CART, and the lock `6e7d` (with 0-3, 10, 11) whenever any bit of 0x8C0F is set | 01 | lock mask | 0x8C0F within 2-6 ms of any of bits 0-3, 10, 11 |

Derived FACTs:
- 0xBC1F at Go CART means RAM execution is locked (0x8C0F) and 46 overrides are off (bit 4) until the host sends 01.
- The host's first status shows 0xAC1F, because bit 12 was cleared at the first wrap with valid words.
- INFERENCE (names only): bit 13 = "link (re)started, not yet acknowledged"; bit 15 = "RAM-execute locked".

---

## 7a. ZA0 UART command 05: an alternate calibration set for N power-ups

**Handler (FACT, `5862-5877`).**
- The message is `00×5 01 05 A B x chk`.
- A is stored at 0x8B9 (`[R7e+eb]`) and B at 0x8BA (`[R7e+ec]`). The third parameter is ignored.
- No reply byte, no CCR change: the handler goes to `5897`, which rewrites CCR 0x18, so the module stays in UART mode.
- X1L does not accept 05: `40e0` sends it to the ignore path.

**The pair (FACT, code).**
- `9e1f-9e32`: if A ≠ 0 and B = 0xFF − A, then R93 bit 4 is set.
- Start-up `2087-20a4` calls `9e1f`. If bit 4 is then set, it does A −= 1 (no borrow below 0) and B += 1. So A counts the power-ups left and B stays its complement.
- `9de4-9e1e` is a background task (task table entry at `22be`):
  - it adds `[0x47C]` × `[0x510]` / 3600 to a 32-bit accumulator at 0x630-0x633;
  - it clears R93 bit 4;
  - if the accumulator's high word exceeds cal `[Rf6+e6]` (ROM 0xE75A = 0x0000), it sets A = B = 0; otherwise it falls into `9e1f` and re-evaluates the pair.
  - INFERENCE: the product is speed × time, so a distance.
- `52b4-52b8` also zeroes A and B, in the Keep-Alive Memory signature-mismatch path `5258-52bc` (the path that sets Rde bit 6, code 512). So a lost KAM ends the mode.
- RAM test: 0x8B9 survives the CPU reset in the run, so it is above the range that start-up clears. INFERENCE: it is Keep-Alive Memory, which `52b4` supports.

**R93 bit 4 switches these readers to a second set of calibration values.** ZA0 Rf6 = 0xE674 at run time:
- `9f29-9f40`: words `[Rf6+82/86/8a/92]` and byte `+97` instead of `+80/84/88/90` and `+96`, that is 0xE6F6/FA/FE/E706/E70B instead of 0xE6F4/F8/FC/E704/E70A;
- `a22a`: `[Rf6+a0]` instead of `+9e`;
- `2805`: `[Rf8+31] << 6` instead of `[Rf8+46]`, a limit on `[R7a+cc]`;
- `842e`, `8b55`, `9f60`: a second table passed to the table routines `71f2` and `717c`.

**Run (FACT).**
- `u05-ZA0-stiopen.txt`: 05/FA stored, and R93 = 0x10 at once (the `9de4` task re-evaluates the pair).
- `u05-ZA0.txt` (default inputs): R93 bit 4 stays 0 until the next start-up. In self-test mode the `9de4` task is not in the task list being run.
- After each CPU reset with RAM kept: 04/FB, 03/FC, 02/FD, with R93 = 0x10.
- 03/03 (not complements) is stored, but it leaves R93 bit 4 clear.
- Echo Module ID still answers afterwards.
- `u05diff-ZA0-stiopen.txt`: valid 05/FA against invalid 03/03, 5 s, engine stopped. Besides the pair and the message buffer, RAM differs at 0x0796-0x079B, 0x045E and scratch registers 0x30-0x35 and 0x88-0x93.
- What the alternate values change with the engine running was not run. It is in the ROM (the readers listed above) and can be run with the engine plant.

**Name.** What Ford called this mode, and what the alternate values mean physically, is outside the ROM. INFERENCE: a time-limited alternate (for example a plant or break-in) calibration. The mechanism above decides everything the module does with it.

## 8. Conflict found on the way (for the KOEO key)

CONFLICT. ZA0's `koeo = [9600]` rests on the bench default of 512 counts on A/D channel 11. ZA0 reads that as a self-test request held from power-on.

Run `za0koeo.txt`: handshake, then `Dcl::trigger_self_test`, with ch 11 set from power-on.
- ch 11 = 512 counts (the default; [0114] = 8000, R2a = 0x40 at 2 s): codes 159 121 334 539 552 553 556 564 563, 33 blocks.
- ch 11 = 1023 counts (STI open; [0114] = ffc0, R2a = 0x00 at 2 s): `ModuleRestarted` at 2.76 s, the same shape as X1L at 19200.

---

## 9. What the [dcl] profile and the session commands should change

**Ledger `[dcl]`** (all `label = "FACT"`, with the `src` lines above). X1L / CBAZA:

| Key | X1L | CBAZA |
|---|---|---|
| `error_word` | `"0x0528"` | `"0x03CE"` |
| `error_init` | `0xBC1F` | `0xBC1F` |
| `exec_lock_mask` | `0x8C0F` | `0x8C0F` |
| `override_gate_bit` | 4 | 4 |
| `frame0_dispatch_bit` | 0 | 0 |
| `frame1_enable` | `0xFFF` | `0xFFF` |
| `exec_address` | `"0x052A"` | `"0x03D0"` |
| `override_table` | `"0x052E"` | `"0x0710"` |
| `override_targets` | `"0x4580"` (13 words) | `"0x5DC2"` (13 words) |
| `override_arm` | - | `{ addr = "0x064E", value = 0xB2 }` |
| `override_silent_blocks` | - | `{ v = 15, src = "cal 0xFDAB" }` |
| `uart_commands` | `[0x82, 0x80, 0x04]` | `[0x82, 0x80, 0x05, 0x04]` |
| `sti` | `{ kind = "hsi", pin = 3, active = "low" }` | `{ kind = "ad", channel = 11, result = "0x0114", request_below = 0x8BC0 }` |

Add `[dcl.error_bits]`, b0-b15, with the table in §7: name, setter, reader. Bits 7-9 get `v = "never set"`, FACT.

Change `status_table`'s note: ZA0 frames 4-9 are now FACT (§2).

**Remove from dcl.md §3 (UNKNOWN table):**
- the rows "most bits of the error word, command 46, ZA0's UART command 05, the frame-1 enable value";
- "how the link recovers from command 80".

Replace them with §3-§7 above.

For ZA0 UART 05 (§7a), add `[dcl.uart05]`:
- `pair = ["0x08B9", "0x08BA"]`;
- `rule = "A != 0 and B == 0xFF - A; start-up decrements A"`;
- `flag = "R93 bit 4"`.

**Session commands:**
1. `dcl_command` 0x80:
   - Stop as soon as the CART's CCR has bit 6 set and bit 4 clear, instead of waiting out 16 s.
   - Report `outcome: "paused"` with the message "the module paused the CART (CCR 0x40) and serves no link until it re-initialises: reset, key_cycle, or the self-test line (<sti from profile>) to request and back (which may clear stored codes)".
   - Session paths: X1L `set_hsi` pin 3 low then high; ZA0 `set_ad` channel 11 below 559 counts, then above.
   - Later DCL commands on a paused link should be refused at once with the same message.
2. Block `status` decodes `error_word` into `error_bits`: the names from the profile, plus `exec_locked` (word & 0x8C0F != 0) and `overrides_gated` (bit 4).
3. `dcl_command` with 41, 42, 43, 45 or 46 sends silent data slots. For 45 that sets bit 10 and the lock, for 46 it zeroes the table, and for 41/42 it zeroes the map.
   - Either refuse these codes in `dcl_command` ("needs data: use dcl_send with rows" or the new commands),
   - or keep them and state the effect in the response (`error_bits`).
4. New commands (optional), each logged:
   - `dcl_override {values: [13 × 0-1023 or null], blocks}`: sends 01 if `overrides_gated`, then streams 46, and returns the destination RAM per entry.
   - `dcl_write {addr, bytes ≤ 10}` with the XOR.
   - `dcl_exec {addr}`: 01 first, then 45. Responses report `exec_locked`.
5. ZA0 UART 05: no new command. `dcl_send bytes` already sends it. `info.dcl` could show the pair at 0x8B9/0x8BA and R93 bit 4.

**Test cases** (`tests/dcl_session.rs` or `dcl_link.rs`). Each is a run in this file's logs:
- `error_word_bits_each_setter`: send each bad-parity case and expect exactly bit 0, 1, 2, 3, 4, 5, 6, 10, 11 or 12 (and 0x8C0F after a 2-6 ms background pass for 0-3 and 10-11), with 01 clearing it.
- `go_cart_error_word_is_ac1f_at_first_status`: first status 0xAC1F.
- `frame1_only_0xfff_enables_data`: 0xFFF gives data words; 0x000, 0xFFE, 0x7FF and 0x0FF give none, with echoes; bad parity or silent give no echo.
- `frame0_only_bit0_dispatches`: 0x001, 0x003, 0x101 and 0xFFF dispatch; 0x000 and 0x002 do not.
- `override_46_needs_01_and_streaming`: before 01 the destination RAM is unchanged; after 01 RAM[0x110] = v << 6; one silent block later the table is 0. ZA0: 0x64E cleared after 15 silent blocks.
- `ram_execute_needs_01_and_locks_after`: 43 + 45 before 01, no call; after 01, [0x6F8] = 0x5A; the next block with IW2 silent gives 0x8C0F.
- `pause_80_recovers_only_by_reinit`: the wire does nothing for 5 s; X1L `set_hsi` 3 low → high gives CCR 0x98 and `dcl_handshake` ok; ZA0 `set_ad 11` 0 → 1023 the same; `reset` the same.
- `uart_80_pauses_from_uart_mode`: Echo Module ID gets no reply afterwards.
- `za0_uart_05_pair`: `dcl_send bytes [0,0,0,0,0,1,5,5,0xFA,0,0xFB]` stores 05/FA at 0x8B9/0x8BA. After a reset that keeps RAM: 04/FB and R93 bit 4 set. 03/03 is stored but does not set the bit.
- `baud_81_unmasked_param`: 0x40 pauses and 0x80 resets every frame. This documents why `dcl_baud` masks the parameter.
