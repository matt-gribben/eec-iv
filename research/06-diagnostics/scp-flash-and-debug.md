# SCP download/execute, DMR, and the flash ID block — what CDAN2 reveals about reflashing and debugging EEC-V

**Status:** research only, 2026-11-21. Mined from the CDAN2 strategy book (source **O06**,
OpenEEC-Project/Strategy-Documents; local PDF `~/Downloads/CDAN2.pdf`, 2239 pp.). Nothing
in the module or the emulator was changed. Technical claims were cross-checked by a second
model (Codex `gpt-6.2-sol`) against the source text and the corpus images; its corrections
(flash-writer location is UNKNOWN not "resident loader"; DMR scope caveats; §6 recast as a
hypothesis) are folded in, and the FF00h/checksum cross-connection was verified empirically.

CDAN2 is a Ford PED-PTE strategy book, software release **7 April 1995**, "FOR USE WITH
EEC-V MODULES: ML2-300, ML2-330, ML2-370" — the same ML2 104-pin 8065 family as the
corpus's CDAN4/CDAN6 (`09-calibrations/CDAN4`, `CDAN6`). It documents the on-module
*strategy* side of the SCP diagnostic link. Page citations are to the book's printed
numbers; line numbers are into `pdftotext -layout` output.

**Labels:** FACT = a source states it (quoted). INFERENCE = reasoned, basis given.
UNKNOWN = says what would settle it. CONFLICT = sources disagree.

---

## 0. Short answer

1. **CDAN2 does not contain the flash erase/program algorithm.** The strategy code does
   not perform a flash write. It *references* an external "SBDS Flash procedure" that can
   modify the ID-block format byte (§3), but gives **no** erase/program sequence and does
   **not** say where that writer lives or how it is delivered. So CDAN2 does not tell us
   how to flash; it is consistent with the blank-96bp conclusion that the algorithm is "in
   a separate Ford Functional and Electrical Engineering Specification" not in the corpus
   (`05-hardware-io/boards/eec-v/blank-96bp/programming.md` §7). *Where the write routine
   actually resides — a resident boot block, a companion chip, or code delivered by the
   tool — is UNKNOWN* (see §6).
2. **The main lever is static, not live: CDAN2 is a decoder ring for the dump we already
   hold.** The corpus `.BIN`s *are* the 112 K flash (both banks, `0x2000–0xFFFF`; reset
   vector at bank 8 `0x2000` is in the image). So the SCP command handlers CDAN2 describes
   in pseudocode — DMR, the Download & Execute FSM, `transform_seed`, the IDBLOCK PID
   assembly — are **already in our image** and can be located and named in a disassembly
   now, no module required. If a self-flash routine exists in flash, it is in that image too
   (§6). CDAN2 tells us *what to look for*; the dump is *where it is*.
   **Settled statically (2026-11-21): no flash erase/program routine is resident** in any of
   the 39 public EEC-V images. An 8065 static scanner (recursive-descent walk + constant-tracked
   store resolution + 100 %-byte pattern sweeps, on the emulator's decoder/bus;
   [`scp-flash/tools/`](./scp-flash/tools/README.md)) finds the SCP
   dispatch table and handlers but **no** flash command/erase/poll sequence and **no** ROM→
   executable-RAM payload copy; the `<0x2000` RAM entry points it does call are download hooks
   (magic-byte-gated), not resident code. The writer is **external** (§6 A-RESULT, cross-checked
   with Codex 6.2 Sol). So the SCP handlers *are* in our image; the flash algorithm itself is not.
3. **Live DMR / Download & Execute only add what the static image cannot give** (§4, §5):
   runtime RAM/KAM, live flash-control register values, and confirmation that nothing sits
   in the regions the `.BIN` omits (per-bank `0x0000–0x1FFF`, any companion window). That is
   the only part that needs a real module — and it's a hypothesis to test, not a proven path.
4. **The flash hardware and its ID block are pinned down and verified** (§1, §3): the ML2
   board is an 8065 with a **112 K Flash EEPROM** on the M-BUS; the 256-byte **ID block is
   at FF00h** (112 K chip) or 9F00h (88 K chip), with a format byte at +13h. **Confirmed in
   the corpus:** all 24 CDAN4/CDAN6 images carry the strategy/part text at bank 1 `FF06` and
   the format byte at `FF13`, and their checksum is zero only with `FF00–FFFF` excluded (§3).
5. **Security:** the seed/key algorithm (`eec_key = abs(2·seed² − 253·seed)`) gates
   *output substitution* (OSC), including the OSC branch of EXECUTE_ROUTINE. The DMR read
   and the RAM download/execute branches show **no** key check in the handlers read (§5).
   INFERENCE: the debug primitives are lightly guarded in this strategy.

---

## 1. The flash hardware (CDAN2 ch.4, p.4-5 block diagram)

FACT. The ML2 104-pin board is drawn as an 8065 with, on the **M-BUS**:

- a **112 K Flash EEPROM** (the program store);
- the **EBC** (SCP / J1850 network controller) and **DUCE** companion;
- a 2.5 K DARC I/O block, EDIS, SLAP/AICE, and the output drivers (UPOD/SSPOD/SCCD/IMP).

Quoted strings: "`| 112K |=====||`", "`| Flash |`", "`| EEPROM |`", "`M-BUS`", "`EBC`",
"`DUCE`", "`104 Pin J1`", header "`FOR USE WITH EEC-V MODULES: ML2-300, ML2-330, ML2-370`".

This confirms, from an OEM source, what `05-hardware-io/boards/eec-v/chipset.md` and the
blank-96bp note inferred: the EEC-V program store on an ML2 box is an in-system **flash**
part on the M-BUS, and the **SCP/EBC chip is the network path** to it. The 112 K size
matches the corpus 8065 images (114688 bytes = 112 KiB; `09-calibrations/CDAN4/group.toml`).

---

## 2. The SCP diagnostic message set (CDAN2 ch.5)

FACT. SCP is the J1850 network. Diagnostics use **node-node messages, mode `10h`**, with a
per-message function byte. The messages that matter for RE/flashing (p.5-18 table):

| Dir | Func | Name | What it does |
|---|---|---|---|
| RX | `23h` | REQUEST_DMR_ACCESS | Direct Memory Request — read memory (§4) |
| TX | `63h` | REPORT_DMR_DATA | returns 4 contiguous bytes |
| RX | `34h` | DOWNLOAD_ROUTINE_ENTRY | begin a RAM download (start addr + byte count) |
| RX | `36h` | DOWNLOAD_BLOCK_DATA | block of program bytes |
| RX | `37h` | DOWNLOAD_ROUTINE_EXIT | end download |
| RX | `B1h` | EXECUTE_ROUTINE | jump to a RAM/internal routine; also OSC/OTM/KAM-reset |
| RX | `3Fh` | TESTER_PRESENT | ODU heartbeat (3–5 s) |
| RX | `2Ch`/`2Ah` | DEFINE/REQUEST_RAPID_PACKET | repetitive data streaming |
| RX | `27h`\* | SECURITY_REQUEST | seed/key (\*via scp_data; §5) |

ODU = Off-board Diagnostic Unit (scan tool / SBDS / end-of-line). Node address `Fxh`.

---

## 3. The flash ID block (CDAN2 ch.5 pid definitions, p.5-128…5-140)

FACT (definitions quoted):

- **IDBLOCKH_ADR** — "single-byte cal constant … the ROM Bank in which the 256-byte Flash
  EEPROM ID Block is located."
- **IDBLOCK_ADR** — "two-byte cal constant … the starting address … of the 256-byte Flash
  EEPROM ID Block. {The value of this parameter would be **9F00h for an 88K chip, and
  FF00h for a 112K chip**.}"
- **IDBLOCK_FMT** — "assigned the CONTENTS of the memory location offset **13h** from
  IDBLOCK_ADR each BG Loop (ie. 9F13 for the 88K chip, and **FF13 for the 112K chip**).
  The value … is **FFh as a default, but can be modified via the SBDS Flash procedure.**
  It is meant to signify how the 256-byte ID block data is formatted such that an ODU can
  request specific information from the EEC with a Direct Memory Request."
- **idblock_adrs** (PID `1100`, double-word) — concatenates IDBLOCKH_ADR, IDBLOCK_ADR,
  IDBLOCK_FMT = {ROM bank, start address, format}.

**Cross-connection — now verified against the corpus (FACT).** The corpus already found
that on the 8065 112 K images, **bank 1 sums to zero only up to FEFF** while bank 8 covers
2000–FFFF (`09-calibrations/CDAN4/group.toml`, `[features].checksum`; `emulator/docs/plans/
eec-v.md:332`). CDAN2 puts the 256-byte ID block at **FF00h for a 112 K chip**. Checking all
24 CDAN4/CDAN6 `.BIN`s (verified 2026-11-21, independently and via `emulator/docs/plans/
evidence/eec-v/scripts/cksum2.py`):

- the combined ROM checksum is **zero only when bank 1 `FF00–FFFF` is excluded**, nonzero
  with it included;
- every image has strategy/part text starting at **bank 1 `FF06`** (file offset `0xDF06`)
  and the **format byte `00h` at `FF13`**. E.g. BBS4.BIN at `0xDF06`: `CDAN4T5.HEX*` …
  `00` at `0xDF13` … `F6ZFNE *`.

So the **256-byte ID block at FF00–FFFF sits in bank 1 and is the region left out of the
strategy checksum** — it is maintained apart from the calibration build. Note `FF13 = 00h`,
not the `FFh` default CDAN2 lists, i.e. the format byte has been programmed (to format 0).
PID `1100`/DMR is how a scan tool reads this identity. IDBLOCKH_ADR is the cal byte naming
the bank (here bank 1).

INFERENCE (not proven): that the SBDS Flash procedure is what writes this page, and the
reason Ford excluded it from the checksum. The empirical layout is FACT; the "who writes it
and why" is reasoning.

---

## 4. DMR — arbitrary memory read over SCP (CDAN2 p.5-27, p.5-65)

FACT. REQUEST_DMR_ACCESS (`23h`) carries a 3-byte address; `scp_data_2` selects the space:

- `dmr_type = 01h` → "four bytes of **ROM Bank1** data starting at address"
- `dmr_type = 08h` → "four bytes of **ROM Bank8** data starting at address"
- `dmr_type = 00h` → "four bytes of **RAM** data starting at address"
- else → GENERAL_RESPONSE `…12h` (invalid format)

Intro text (p.5-27): "The DMR is a request for the contents of an EEC memory address
location … the response message will include the contents of the requested address plus
the following three memory locations." No seed/key gate is shown on the DMR handler.

**Consequence:** over SCP a tester can read bank-1 ROM, bank-8 ROM, or RAM, 4 bytes per
request, with no key check in the handler read here. Caveats: the book does not
specify behaviour for unmapped addresses or whether there is any address-range limit (the
DMR handler in our images decides both; not traced yet), or whether memory-mapped
flash-control registers are visible this way (hardware, UNKNOWN) — so "read anything" is
an expectation to test, not a documented guarantee.

---

## 5. Download & Execute — upload and run 8065 code in RAM (CDAN2 p.5-32…5-55)

FACT. "A facility to download data and diagnostic routines to EEC RAM is provided to
improve vehicle serviceability. The routine will allow **download to RAM registers ONLY**.
There are currently no boundary checks to limit the download to the 200 Byte SBDS RAM
area." (p.5-32). So the download target is RAM, not flash — this is **not** itself a
flasher.

Finite state machine (p.5-32):

1. **DOWNLOAD_ROUTINE_ENTRY** (`34h`): block-transfer format `80h` only ("no handshaking
   required"); carries total byte count + 3-byte start address. Gated by
   `SCP_DWNLD_ST = dwnld_not_ready` and `PUTMR > 4 s` (power-up timer). → state 1.
2. **DOWNLOAD_BLOCK_DATA** (`36h`): program bytes, repeated. → state 2.
3. **DOWNLOAD_ROUTINE_EXIT** (`37h`): normal exit if remaining count = 0. → state 3.
4. **EXECUTE_ROUTINE** (`B1h`), with a 2-byte command selecting the mode:
   - `command = 8002h` → "execute downloaded routine at a 2-byte address **with the normal
     EEC strategy running**" (sets DLOAD_PROG_STRT / DLOAD_EXEC_KEY; the jump is taken in
     SCP_BKGND_COMx).
   - `command = 8102h` → "execute downloaded routine … which will **take control of the
     EEC**", allowed only while `CRKFLG = 1` or `UNDSP = 1` (crank / underspeed), and it
     asserts `NO_FUEL_SCP` (injectors disabled while the downloaded routine runs).
   - Holding execution requires TESTER_PRESENT (`3Fh`) every 3–5 s (ODU_UP_TMR); a
     heartbeat timeout resets the download state machine.

Discrepancy to note (FACT): the overview (p.5-33) says normal DOWNLOAD_ROUTINE_EXIT needs
the remaining byte count = 0, but the detailed exit handler (p.5-54) keys off the state
register and shows no count check. Which governs is decided by the exit handler in our
images (SCP dispatch table, §6 A-RESULT) and is not traced yet; relevant if you script the FSM.

FACT. The seed/key security is attached to **Output State Control / PARAMETER_SUBSTITUTION
(`30h`)** and output substitution, *not* to DOWNLOAD/EXECUTE in the read sections. The
transform (p.5-? transform_seed): "`eec_key := abs(2*OSC_SEED**2 - 253*OSC_SEED)`";
"Do not store eec_key in RAM"; OSC also needs a per-channel enable mask and an operational
check each BG loop (four-layer scheme, p.5-34).

INFERENCE (medium): the DMR read and the RAM download/execute paths are gated only by the
state machine + heartbeat (+ crank mode for the take-control variant), not by seed/key. A
"download not ready / PUTMR > 4" guard and format `80h` are the only barriers to loading
code in this strategy. Whether a later strategy level gates these more strongly is decided
by its own handlers (the dispatch table is in all 39 public EEC-V images, §6 A-RESULT) and
is not traced yet.

INFERENCE: the gate is weak because Ford treated physical access to the SCP bus + an
authorised SBDS as the real security boundary (the OSC overview says the scheme is
"designed to prevent activation by any means other than through the SCP interface with an
authorized ODU", p.5-34).

---

## 6. Using this to flash / debug the module (static first, live only for the rest)

**We already hold the dump, so start static, not live.** The corpus CDAN4/CDAN6 `.BIN`s are
the full 112 K flash (bank 1 + bank 8, `0x2000–0xFFFF`), and the 8065 boots from it (reset
vector bank 8 `0x2000`, in the image). DMR-dumping a module to *get* the strategy, or to get
code that is already in flash, buys nothing — we have it. The order of work follows from that.

**A. Static RE of the image we already have (do this first; no module, no risk).**
CDAN2 is the decoder ring. Each pseudocode block names registers and constants that are
findable in the disassembly:
- the **SCP message handlers** — DMR (`23h`), the DOWNLOAD/EXECUTE FSM (`34h/36h/37h/B1h`),
  `transform_seed`, `SCP_DWNLD_ST`, `DLOAD_PROG_STRT/_EXEC_KEY` — are strategy code, so they
  are *in bank 1/8 already*. Locate and name them (Ghidra/SAD) to confirm the protocol and
  the exact gates against real code, not just the book.
- the **IDBLOCK PID assembly** (`idblock_adrs`, read from `IDBLOCK_ADR+13h`) and the ID block
  at FF00h (§3) — already verified present.
- **the open question that actually matters:** *is a flash erase/program routine present in
  the image?* The CPU can't execute from flash while erasing it, so a self-flash routine is
  typically copied to RAM and run there — i.e. it would appear in flash as a block that gets
  relocated, reached via the Download & Execute path or an SCP command. Search the dump for
  flash-control register writes (12.75 V program-mode enable, bank-select-as-program-enable,
  erase/security-unlock sequences — HWREF ch.10 conditions). **If it is in the image, the
  algorithm is recoverable now, purely statically.** Done: see A-RESULT below.

**A-RESULT (static scan, 2026-11-21): no flash erase/program routine is resident in any of
the 39 public EEC-V images.** Done with a purpose-built 8065 static scanner built on the
emulator's own decoder and banked bus (`emulator/src/decode.rs::decode_8065`, `Bus::peek65`):
a recursive-descent walk from the reset vector and the 40 interrupt vectors in every bank,
following calls/branches/`ROMBANK` prefixes and jump tables, with a local constant-tracker to
resolve store targets, plus whole-image (100 %-of-bytes) byte-pattern sweeps that do not
depend on the walk reaching the code. Reached coverage: 78–83 % of bytes on the 112 K CDAN4/
CDAN6 images (banks 1,8), 73–77 % on the 256 K CBR2/MPON (banks 0,1,8,9), ~18 % on the NGIC9
256 K set. What the scan found (FACT, reproducible; the scanner is `flashscan` in
[`scp-flash/tools/`](./scp-flash/tools/README.md), with the 39-image `summary.txt`):

- **No store resolves into the program/flash window (`0x2000–0xFFFF`) except two known RAM
  probes.** On every 112 K image the only resolved writes above `0x2000` are the
  write-complement-compare-**restore** word probe at bank 8 `~FE7A/FE83` (R46 = `E002`), the
  RAM-presence test already documented for the 8061 corpus (it restores the original word
  immediately — not a flash write). On the 256 K CBR2/MPON the scanner also flagged ~700
  "stores ≥ `0x2000`", but these all hit a scattered high data-RAM/KAM block (~`F000–F5FF`,
  reached via the **data** bank) holding ordinary variables (values 0/1/2/3, write-and-reuse)
  — no command, no erase, no status-poll-with-delay.
- **The one `ldw #AAAA / ldw #5555` pair (bank 8 `~9414`) is a RAM march test, not an AMD/Intel
  flash unlock.** It writes `AAAA` then `5555` to `[R46]`, reads each back **in place** with
  `cmpw`, saves/restores the original, and walks R46 across `2000–FFFE`; a following loop
  (`~945B`) sums that range (a checksum). Flash cannot be written and read back in place, and
  a real unlock writes `AA`→`5555`/`55`→`2AAA` as *addresses*, not `AAAA`/`5555` as *data* to
  a walking pointer. So this is the ROM/RAM self-test, the runtime side of §3's checksum.
- **The isolated flash-command-shaped constants** (`stb #40,[R46++]`, `stb #80,[Rdc+64]`,
  `stb #AA,[Rd6+9f]`) are each explained by surrounding code as SCP/output-register or
  KAM/security writes (the `~93xx` cluster with `#5575`/`#AA` and the compare against `[031F]`
  works the `0x0400`-region RAM, not flash) — none is a command+erase+poll sequence to a fixed
  flash command register.
- **Codex 6.2 Sol (advisor) raised the one real counterexample:** a writer stored in ROM as a
  payload, copied to RAM, and executed there would read as *data* to the walker. Checked and
  ruled out for these images: (a) there is **no resident code below `0x2000`** — the 112 K
  files don't cover that range at all (per-bank content starts at `0x2000`), and in the 256 K
  CBR2/MPON/NGIC9 files the `0x0000–0x1FFF` of **every** bank is entirely `FF` (erased; MPON
  bank-0 has one stray `EA`), so any routine that executes from the `<0x2000` RAM window is
  **not** in the dump and must be placed there at runtime; (b) the transfers into that
  window that the walk/sweeps find (`call 1442/1bbf/1F1C/1FA1/182A/17F5…`) are either
  misaligned/false decodes or **download hooks** — e.g. BBS4 `FE70` reads `[1F1C]`, compares it
  to a magic `F2`, and only then `call 1F1C`, exactly CDAN2's "download to RAM, execute at a
  2-byte address" pattern (§5); (c) every ROM→RAM copy whose destination resolves to a constant
  in the `0x0400–0x1FFF` executable-RAM window fills a **data** buffer (SCP TX buffers `0C00`/
  `0900`, calibration/KAM scratch `05xx–15xx`) and **none** of those destinations coincides
  with an execution-transfer target. So the executable RAM is filled by external download, not
  by a resident ROM payload.
- **Corroboration (FACT):** the scan did locate the **SCP command-handler dispatch table** the
  rest of this note predicts — bank 1 `~5E12`, 3 bytes/entry, mapping SCP function bytes
  `03,13,14,22,23,25,27,2A,2C,30–37,3F,B1` to handlers at bank 1 `8F41+` (DMR `23h`, the
  download/execute family, PARAMETER_SUBSTITUTION, IDBLOCK). The SCP diagnostic layer **is** in
  the image (as §2/§4/§5 say); none of its handlers is a flash writer.

**Conclusion (INFERENCE, strong): the flash erase/program algorithm is not in the banked
strategy image — it is external**, consistent with CDAN2's "SBDS Flash procedure" reference
and with **U-a**: the writer lives in a region the `.BIN` omits (per-bank `0x0000–0x1FFF`, a
boot block, or a companion-chip window) or is delivered as a downloaded RAM routine. Residual
weakness: the NGIC9 set is only ~18 %-walked, though its 100 %-byte sweeps are also clean, and
a non-locally-computed store pointer could hide a single write from the constant-tracker. The
live route (§B) is therefore the way to the algorithm itself.

**B. Live work — only for what the static image genuinely cannot give.** A real module + an
SCP/FEPS interface adds:
- **runtime state**: live RAM, KAM, and the *values* in flash-control registers while the
  SBDS Flash procedure runs (static code shows the writes; only a live capture shows the
  sequencing/timing and any handshakes);
- **coverage of the regions the `.BIN` omits**: per-bank `0x0000–0x1FFF` (register file /
  SFR / RAM) and any companion-chip address window — confirm nothing executable or
  unexpected lives there (DMR `00h`/`01h`/`08h` spaces; §4);
- **ground truth**: replay the DMR / Download&Execute handlers against silicon to validate
  the static reading and the emulator model (§7).
Use `8002h` (strategy running) for reads; `8102h` take-control only on the bench with
injectors disconnected (HLOS can fire injectors from PIP — blank-96bp §6).

This live step rests on things CDAN2 does **not** establish — treat as UNKNOWN:
- **U-a:** whether the flash writer is in the banked image at all, or lives in a region the
  `.BIN` omits (companion mask ROM, etc.). Answered by §A-RESULT: not in the banked image.
- **U-b:** whether DMR can read wherever the flash-control registers sit (range/visibility
  unspecified — §4).
- **U-c:** whether a RAM-downloaded routine may legally reach a flash entry point (the
  documented EXECUTE modes are a diagnostic execution path, nothing more).

**C. What is still missing (UNKNOWN).** The flash erase/program sequence itself: the 12.75 V
program/erase conditions (87F66-class part, HWREF ch.10) and the unlock + write routine.
§A did *not* find it in the image (A-RESULT), so it lives outside the banked flash (U-a)
and §B is the way in. CDAN2 points at it
("SBDS Flash procedure") but does not contain it.

**Related, lesser SCP download paths CDAN2 *does* document (FACT), for contrast:**
- PID `E100` (`scp_odu_ram`) reports the base of the **200-byte ODU user RAM area** that
  Rapid Packets share — the sanctioned scratch region for downloaded routines (p.5-146).
- Ch.8 documents a genuine **data-only** download into that area for a fuel-monitor test
  (FAR_MUL via SCP, "44h → ready for download"; p.8-321…). This is parameters, not code.
- Ch.22 (Alternate Calibration) uses an **end-of-line start counter** (`NO_OF_STARTS` + a
  one's-complement check byte) "downloaded at end of line via SCP" — a counter, **not** a
  calibration-image transfer. Don't mistake it for flashing.
- Ch.32 documents the module's own **16-bit zero-sum ROM self-test** (sets `P0605` on
  failure) — the runtime side of the checksum in §3; no bank limits are specified there.

---

## 7. For the emulator

The EEC-V V-series work currently loads these 8065 images "V1 core only: … no 8065
interrupts, timers or HSO" and SCP is class 'no' in DCL terms
(`09-calibrations/CDAN4/group.toml`). CDAN2 gives an implementable spec for the **SCP
node-node diagnostic layer** and the **Download & Execute FSM** (§2, §4, §5), which would:

- let the emulator answer DMR reads and accept downloaded RAM routines — a clean way to
  **inject and run test code** inside the emulated module (a debug/bring-up hook);
- give a concrete target for an SCP/EBC device model (message modes, state register
  `SCP_DWNLD_ST`, timers ODU_UP_TMR/PUTMR);
- model the ID block at FF00h and PID `1100` so identity reads behave.

Scope note: this is diagnostic-layer behaviour, independent of the still-missing 8065
HSO/timer model; it could be built before full integrated-ignition support.

---

## 8. Open questions this touches

- `11-j3-interface/open-questions.md` **Q7** (which J3 pins reach flash VPP/ERASE): CDAN2
  does not answer the J3/in-circuit side, but shows the **SCP** side is the OEM path and
  that the write routine is not in the banked strategy image (§6 A-RESULT). Partial.
- `04-memory-map/open-questions.md` **U4/U4b** (flash control register map): §6-A found no
  flash writer in the image, so only §6-B (live) remains. The ID-block address
  (FF00h/9F00h, +13h format) is now FACT.
- New: *does DMR/Download-Execute require seed/key in any EEC-V strategy level?* (§5).
  The handlers in the 39 public images decide it (not traced yet); another strategy book
  or an SCP bus capture would also show it.
- **Resolved (FACT):** the FF00h ID block is confirmed in all 24 corpus CDAN4/CDAN6 images
  (§3) — text at `FF06`, format `00h` at `FF13`, checksum excludes `FF00–FFFF`.
- **Resolved (§6 A-RESULT, 2026-11-21): is a flash erase/program routine present in the
  banked image? No.** A static 8065 scan of all 39 public EEC-V images (recursive-descent
  walk + constant-tracked store resolution + 100 %-byte pattern sweeps, built on the emulator
  decoder/bus; cross-checked with Codex 6.2 Sol) finds no flash command/erase/poll sequence,
  no store into the flash window beyond the known `E002` RAM probe, and no ROM→executable-RAM
  payload copy. The `<0x2000` RAM entry points called are download hooks, not resident code.
  So the writer is **outside the banked flash (U-a)**, and the live DMR/Download-Execute route
  (§6-B, U-b, U-c) is the way to the algorithm itself. This also settles the EEC-V angle of
  Q7 (`11-j3-interface`): the writer is *not* in the banked strategy — it is in a region the
  `.BIN` omits or is tool-delivered. Scanner and results:
  [`scp-flash/tools/README.md`](./scp-flash/tools/README.md).
- New (§5): DOWNLOAD_ROUTINE_EXIT count-check discrepancy between overview and handler.

---

## Sources

- **O06 / CDAN2** strategy book (`~/Downloads/CDAN2.pdf`): ch.4 block diagram (p.4-5),
  ch.5 SCP interfaces — message table (p.5-18), PID/DMR features (p.5-27), Download &
  Execute (p.5-32…5-33), REQUEST_DMR_ACCESS (p.5-65), EXECUTE_ROUTINE (p.5-54),
  PARAMETER_SUBSTITUTION + transform_seed (p.5-34, p.5-59), pid definitions incl.
  IDBLOCK*/idblock_adrs (p.5-128…5-140), alternate-calibration EOL download (ch.22).
  Already catalogued: `00-index/SOURCE-CATALOG.md` → O06; `07-tools-and-community/`.
- Corpus cross-refs: `05-hardware-io/boards/eec-v/blank-96bp/programming.md` (tool/J3
  flash route, risks), `05-hardware-io/boards/eec-v/chipset.md` (EBC/SCP, DUCE),
  `09-calibrations/CDAN4/group.toml` & `CDAN6/group.toml` (112 K, checksum FEFF/FFFF,
  SCP class, VID text), `04-memory-map/` (banks, VID), HWREF ch.10 (87F66 flash).
