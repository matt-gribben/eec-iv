# Plan: EEC-V (8065) support, aimed at the Scorpio Cosworth BOB and the Mondeo V6

**Evidence** for this plan (census, scan tools, the 8065 shim, trace excerpts, web captures, the vehicle report) is in [`evidence/eec-v/`](./evidence/eec-v/).

**Status:** V1 built on branch `eec-v-v1`, 2026-11-19, merged `ecfc395`. **V2 built** on branch `eecv-v2`, 2026-11-25 (build plan `docs/plans/evidence/eec-v/build-plan.md`, V2-0 to V2h): V2 proof 1 holds (`p3m_passes_the_health_verdict`); proof 2 holds for 48 of 53 images at V2h and for 52 of 53 since V3d's LSI D echo, 76 of 77 with the eecanalyzer images of V3e (all catalogued banked images and P3M; N9XL1N6 enters HLOS; CBR2, MPON, Roger_Stock and PYAF246 took watchdog resets before Hx-D; `tests/eec_v_verdict.rs`), NGIC asserted at its 6,000-tick p31 phase; proof 3 is not built (its own harness needs the companion receive protocol and the R7D bit 7 writer traced); proof 4 holds (`cbr2_dispatcher_runs_with_tasks_under_ei`); proof 5 is the window census `docs/plans/evidence/eec-v/window-census.tsv`. **V3 built** on `eecv-v2`, 2026-11-25 (V3a-V3e): `bank:addr` through the core, ledgers, session and bench, with bounded file reads; strategy identity from a walk by banks (V3.1: NGIC9's 12 members share one key, groups differ, a remapped image keeps its key); the EEC-V group files became 24 ledgers keyed by it, read as `Arc`; tables and curves found and read in their data bank (V3.2: NGIC9A5 looks up 1:2132 at 1500 rpm with PATS patched off, and the LSI D echo Hx-D, which also lifts proof 2 to 52 of 53); eec-dis agrees with dantob's listing at the reset path and every vector stub (V3.3). the eecanalyzer EEC-V folders imported (24 images, 8 new ledgers; the catalogue holds 76 EEC-V images). Not built in V3: ledger code labels (no ledger section for them), `key_cycle`/`kam` for P3M and NGIC, and shots 122-127. **RUTH on the engine plant** (started early, build plan §0.5): a warm key start, idle on its own fuel and EDIS-6 multi-spark, and closed loop near λ 1, in the core (`tests/ruth.rs`) and the UI's Vehicle tab; V4-V5 otherwise planned. V1 code: `src/image.rs` (classifier), `src/bus65.rs`, `src/cpu65.rs`, the 8065 decoder in `src/decode.rs`, `eec-dis`/`eec-run`. What the V1 proofs showed (FACT, run output of the tests named):
- **EEC-IV unchanged.** The 112 healthy public EEC-IV images give the same `eec-run` verdict, 100k-instruction trace hash and 2M-instruction final-state hash as on 703f850, and all load as `CpuKind::I8061` (`tests/eec_iv_regression.rs`, baseline `testdata/eec-iv-regression.tsv`).
- **Proof 1** (`tests/eec_v_sfr100.rs`). `0x100_v001` reproduces both logs: 100 (VILE) with Table 6-6 banking, 15162 (P3M) with A0 ignored. `0x100_v002`, one test at a time, reproduces all 10 VILE results and every SFR read-back column except SFR1E (logged 0xFF1F, emulated 0xFF00, UNKNOWN). In P3M mode it reproduces 9 of the 10 results, with the input levels the log implies (expander inputs 0, 0, 0, 2; HSI pins 0xDE), under an INFERRED rule: on P3M an odd word-direct register below 0x24 is a byte reference to that SFR, read back with 0xFF above it. The tenth reads the timed A/D (V2). Also inferred from these logs: a word write to 0x0C does not write 0x0D.
- **Proof 2** (`tests/eec_v.rs`). All 39 EEC-V images and P3M map; the code checksum sums to 0 for 39 of 39; XDT2 is [8, 1] and A4X2 is found by its sjmp stub; the swapped map fails on all 27 112 KB images; for 256 KB images the checksum allows 10 orders (NGIC9A5) and 2 (CBR2), and the content rules pick [0, 1, 8, 9].
- **Proof 3.** BBS4, XDT2, NGIC9A5 and CBR2 boot through banking to the I/O-expander poll with no illegal opcode and no fetch outside code. With the expander inputs at 0xFF the poll never ends, so the 8065 watchdog resets them (steps 29,907 / 29,903 / 61,664 / 27,542).
- **Proof 4.** Unit tests at BBS4 `8:2155`/`8:217d`, CBR2 `9:4259` (writes 0x0122, ASP untouched) and CBR2 `8:3018`-`3058` (ASP, stack bank 1, RETEI ALT) pass.
- **Proof 5, partly.** P3M runs 10M instructions with no illegal opcode and reaches its main loop (BANK0 46,803 times) **only with the watchdog off**. With it on, P3M is reset in its ROM checksum loop (`8:3305`), which runs longer than a watchdog period with no reference to 0x05. FACT: P3M references 0x05 in an interrupt handler (`8:4380 incb R5`, in a routine ending in RETEI at `8:43e0`). INFERENCE: on the module, that handler keeps the watchdog serviced during the checksum, so this proof needs the V2 interrupts.
- **Brought forward from V2:** the 8065 watchdog (P5: 16 overflows of master-timer bit 7, any byte reference to 0x05, started by the first write), because the 8061 period reset every banked image during boot.
- **Session edits.** The boot bank (8) has one copy, `Bus::mem[0x2000..]`, which the 8065 core fetches and reads; the other banks live in `Ext65::banks`. So `PokeCal` and code edits in the boot bank run after a reset on P3M and BBS4, as they do on an 8061 image (FACT: `tests/eec_v.rs` `a_session_code_edit_in_the_boot_bank_runs`). Edits outside bank 8 cannot be made through the session yet. `Session` maps the boot bank to its own file slot from the bank map, so export without edits gives back the file and an edit lands in bank 8's slot only (FACT: `tests/eec_v.rs` `a_session_exports_a_multi_bank_image_in_file_order`, BBS4, XDT2, CBR2 and P3M; before the fix, BBS4 exported 56,569 bytes different with no edits and CBR2 56,749). Exporting edits to the other banks waits for the file-order export in M4/V3.
- **POPP right after a ROMBANK-prefixed unconditional branch** keeps its own MB, and the fetch latch follows it at the next taken branch (INFERENCE; HWREF 6-69 forbids only ROMBANK and ALT PUSHP there, silicon UNKNOWN). FACT: the byte pattern occurs at CBR2 `9:f9e4 rombank 9; sjmp fb75` (`9:fb75 popp; ret`) and MPON `9:fa9b rombank 9; sjmp fc2c` (`9:fc2c popp; ret`). UNKNOWN: whether those bytes are code that runs (nearby bytes decode as `skip` and as a call into data); a review run counted no such POPP in 5M instructions with interrupts off.
- **V2 groundwork (traced 2026-11-22).** How every EEC-V family and P3M use the interrupt controller, the timers and the HSO is traced from the ROM images in `research/02-processors/8065/v2-groundwork/`: one note and claim table per family (746 claims, 23 of them from a critic pass), and a README with the cross-family tables and the V2 oracle (§f there). Headlines (FACT): every family's HSO source is p30 (code 0x16); no family enables a timer interrupt; NGIC9 and NGICA2Z enable no HSI interrupt either; CDAN4, CDAN6, CQAB1 and RZASA wait in the tick ISR for LSI A = 0x64 after writing 0xE4, which the §3.4 echo model fails. No emulator code was written.
**Scope:** `eec-emu` core (`src/`), `eec-bench`, `eec-ui`, and the profiles and ledger from the other plans.
**Paths:** code paths are relative to `emulator/`; research paths are relative to the repo root. Line numbers are as of main on 2026-11-19. Worktree builds are moving `engine.rs`, `session.rs` and the UI, so treat every line number as a pointer to a symbol, not a fixed address.
**Labels:** **FACT** (a source, a `file:line`, a ROM address, or run output), **INFERENCE**, **UNKNOWN**.

**Where the evidence lives:**

- **Corpus:**
  - `research/02-processors/8065/`
  - `research/11-j3-interface/`
  - `research/09-calibrations/`
  - `research/10-sources/8065/`
- **Ford manuals:** HWREF is the Ford *EEC-IV Custom IC Architecture & Hardware Reference* and SWMAN is the Ford Software Manual, both in `research/10-sources/8065/`. Their pdftotext output is in scratch as `hwref.txt (regenerate with pdftotext from research/10-sources/8065/)` and `swman.txt (regenerate with pdftotext)`.
- **Scratch:** everything else is under `evidence/eec-v/`, called `evidence/eec-v/` below:
  - `census/`: a static walk of each image.
  - `scan/`: an 8065-aware walker and disassembler.
  - `scripts/cksum2.py`: the code-derived checksum.
  - `shim/`: an 8065 CPU and bus shim.
  - `bbs4_trace_head.txt (first 2 MB)`, `cbr2_trace_head.txt (first 2 MB)`: run traces.
  - `dl1/`, `dl2/`, `dl3/`: raw web captures.
  - `eec-v-targets-report.md`: the full vehicle-level report.

---

## 1. Goal and targets

**User's goal, quoted:** "I think the mondeo example is EEC-V, but the bob version of the cossie engine was also EEC-V, only the boa was EEC-IV, so I'm hoping we can eventually extend the emulator to cover the EEC-V as well".

**Goal:** the emulator runs EEC-V (8065) images to the same standard M6 reached for EEC-IV. The bar is:
- they boot, take interrupts and service the watchdog;
- identity, table hooks and the workbench work on them;
- they drive a plant through their own outputs.

Every step works on public images first, so a BOB dump can be brought up quickly once one exists.

### 1.1 Targets

| Target | Generation | Ignition | Public image? | Notes |
|---|---|---|---|---|
| **Scorpio Cosworth BOB** (2.9 24V, 1995-98) | **EEC-V**. FACT, fordscorpio 24valve raw text: "The new engine code is BOB. The new extended EEC V engine management system…" | **EDIS-6** (a separate EDIS module, not integrated ignition). FACT, fordscorpio 24vlooms and eecv raw text: "on the 24 valve the EI is mounted on the offside wing"; PIP arrives on engine-computer pin 49 | **None** (FACT: grep of `catalog.tsv` and `skipped.tsv` for ABAR/ABAT/EXIT/AMOK finds nothing) | **Strategy:** ABAR0, file ABAR0AC, part 95GBHD, reflashed to file ABAT0VX / part 95GB-12A650-HG (FACT, fordscorpio pcmupdate raw text). **Catch code EXIT:** a corpus claim only (`research/09-calibrations/README.md:60`), not re-verified. **AMOK:** in conflict (§9). **Connector:** 104 pins (INFERENCE from "pin 103"). **PATS:** fitted on some cars, and non-PATS pin variants exist (FACT) |
| **Mondeo 2.5 V6** (Duratec SEA) | **The user believes it is EEC-V.** Findings: Mk1 (before 08/1996) is **EEC-IV** over DCL/CART (web summaries: obdtester, fordbook). Mk2 (08/1996 on) being EEC-V is INFERENCE | Mk1: EDIS-6 (FACT, `research/10-sources/edis/msns-findedis-euro.txt:6`). Mk2: UNKNOWN | None (FACT, grep) | "The Mondeo example" in the engine-physics scratch uses the public **CZAW0/T4J1** EEC-IV image as a stand-in (`the engine-physics plan` §0.6). A real Mondeo image is classified by its image itself (§1.2), not by belief |
| **General EEC-V** | 8065, 2 or 4 external banks, or 1 | per strategy | **39 public images**, plus P3M (single bank) | These are the bring-up set (§4). All are US or Australian strategies. None is European (FACT, survey) |

### 1.2 How to tell a Mondeo or BOB image's class (INFERENCE, rule)

- **8061 / EEC-IV:** the file is 56 KB or 64 KB and has 8 vectors at 0x2010-0x201F.
- **8065 / EEC-V:** the file is 112 KB or 256 KB, or a 56 KB single-bank image with vectors to 0x205F and SP at 0x20 (FACT, the P3M detection in `research/08-emulator-notes/implementation-findings.md` F8).

The loader in V1 makes this decision automatically and records it in the session log. A Mk1 Mondeo image needs no 8065 work. It needs EDIS-6 (`ignition-edis.md`) and possibly PATS (§3.7).

### 1.3 Expected BOB image layout (INFERENCE)

BOB parts are 1995-98 Ford (95GB). The public images of that era are all 2-bank 112 KB:
- CDAN4: '96-97.
- CCAQA: '94-95.

The 4-bank images are later:
- NGIC9: 2002.
- RZAU1: 2004.

So BOB is most likely a 2-bank 112 KB image (banks 1 and 8). The plan supports both layouts either way.

---

## 2. What exists

### 2.1 Emulator (FACT, code)

- **ROM loading.** A single flat 64 KiB `Bus::mem` (`src/bus.rs:19`). `Bus::load_rom` (`src/bus.rs:57`) rejects 112 KB and 256 KB files with `unsupported image size … (multi-bank 8065 images not supported yet)` (`src/bus.rs:66`).
- **CPU.**
  - The stack pointer is fixed at `SP_ADDR = 0x0010` (`src/cpu.rs:26`).
  - The PSW high byte is hard-coded `0x7F00` (`src/cpu.rs:44`).
  - `decode.rs:410` treats 10 (ROMBANK), F4-F6/FD (BANKn) and the other 8065 bytes as illegal.
- **Peripherals.** `src/periph.rs` uses 8061 constants:
  - `TIMER_PRESCALE` 12 (l.36);
  - `WATCHDOG_STATES` 49,152 (l.38);
  - `AD_STATES` 176 (l.40);
  - `STATES_PER_SECOND` 5,000,000 (l.42);
  - `HSI_FIFO_DEPTH` 11 (l.46);
  - `HSO_CAM_DEPTH` 12 (l.48).

  `STATES_PER_SECOND` is also compiled into `src/engine.rs:24` (`SPS`), the harness, `session.rs` and the UI's `ROUTINE_POLL_STATES` (`machine.rs`).
- **Companion-chip space.** `EXT_IO` 0x0900-0x09FF (`src/bus.rs:15`) is plain RAM with optional input overrides (`bus.rs:93`).
- **Other 8061 assumptions:**
  - Identity walks 8 vectors (`src/identity.rs:449`) and writes SP at `SP_ADDR` (`identity.rs:755`).
  - Session ROM export and diff index `mem[0x2000..=0xFFFF]` (`session.rs:880`, `896`, `1395`).
  - KAM is `A9L_KAM` 0x0700-0x07FF (`harness.rs:91`; `eec-run.rs:98`).
  - The UI keeps `interrupts: [u64; 8]` (`ui/src/machine.rs:290`) and `USUAL_ROM_SIZES` with no 112/256 KB entries (`ui/src/app.rs:734`, `744`).
- **README.**
  - M6: 112 of 113 public EEC-IV images pass the `eec-run` health verdict. The 113th is P3M, which is 8065 code.
  - M8 (8065) is not started.
  - `tables.rs` table discovery does not cover EEC-V.

### 2.2 Corpus

- **8065 checklist and tables.** `research/02-processors/8065/emulator-deltas.md` (a P0/P1/P2 checklist) and `tables.md`.
  - Table 6-6 (RAM banking) is transcribed in §5a.
  - Table 6-20 (40 vectors) is in §5b.
- **HWREF is present as a real PDF**, and pdftotext works on it. One gap: Chapter 18 (EEC Bus Controller) is missing. FACT, HWREF p.441: "Chapters 18 (EEC Bus Controller), 19 (FX-61 MBus Interface), and 20 … are currently unavailable".
- **Test programs.** `research/09-calibrations/roms/test-programs/sfr-0x100/` has `0x100_v001.bin`/`v002`, which switch to 8065 mode at 0x2204. It includes logs from real P3M and VILE modules (`.xls`).
- **Public images.** `research/09-calibrations/roms/public/catalog.tsv` lists 39 EEC-V images (§4) and P3M (`eec-iv/mercury64/KID2/P3M.bin`).
- **J3 for EEC-V.** `research/11-j3-interface/` has:
  - the bank-select pins BS0 (J3-26) and BS3 (J3-24);
  - a per-bank dump procedure (§3, §3b);
  - a VFA2 EEC-V logic-analyser capture;
  - the Son of EECSucka v5.01 (EEC-V) source.

### 2.3 Scratch prototypes from this survey (FACT, run output)

- **Census.** It identifies every image's banks and its 8065-only opcodes (§3.2).
- **Code-derived checksum.** All 39 images sum to zero under their real bank order.
- **8065 shim.** About 250 changed lines over a copy of `cpu.rs`, plus a banked bus:
  - It boots BBS4, CBR2, NGIC9A5 and P3M through banking with no wild PC or illegal opcode.
  - It runs every new opcode: ROMBANK to banks 0, 1, 8 and 9; BANK0-3; RETEI; ALT.
  - It runs **with interrupts disabled**, so **no 8065 interrupt has ever been exercised**.
  - Every banked image then stalls on the I/O-expander serial port (§3.4).

---

## 3. The deltas

Each item gives its label, its source and the code it touches. The sizes are INFERENCE: new or changed Rust lines, from the cpu survey.

### 3.1 CPU

| # | Delta | Label and source | Code | Size |
|---|---|---|---|---|
| C1 | SP at 0x20; second stack pointer (ASP) at 0x22. SP and ASP are always read from RAM bank 0; interrupt entry always uses SP | FACT: HWREF Table 6-5 (p.6-15), Table 6-6 note 3, §6-5.15.1. FACT, run: on the unmodified emulator, BBS4 step 3 `ldw R20,176` is taken as plain RAM; the first call pushes to 0xFFFE | `cpu.rs` `SP_ADDR`, `push16`/`pop16`, `sp()`; `identity.rs:755` | 40 |
| C2 | New opcodes:<br>- `10 nn` ROMBANK: a one-instruction prefix, +2 bytes, +4 states.<br>- F4/F5/F6/FD BANK0-3: write PSW bits 9-8.<br>- F1 RETEI: RET, then I = 1.<br>- FE before a stack op is ALT: CALL, SCALL, RET, RETEI, PUSHW/POPW, PUSHP/POPP. Elsewhere FE stays SIGND.<br>- 99 instructions in all; FF stays NOP | FACT: SWMAN 3-1/3-4; HWREF §6-5.13.3; census and shim runs | `decode.rs` `decode()`/`decode_body()`: a prefix field plus `Bank(n)`, `Retei`, `alt`; disassembler mnemonics | 120 |
| C3 | PSW layout: I (15), bit 14 fixed 1, MB3-0 (13-10), RB1-0 (9-8), then the flags. Reset value 0x6000, i.e. bank 8. PUSHP and POPP carry MB and RB | FACT: HWREF Fig 6-5 / Table 6-7 (p.6-22), §6-5.13.6 | `cpu.rs` `Flags::psw`/`set_psw`, `reset()` | 30 |
| C4 | Register file: 992 bytes in 4 banks of 0x100, all keep-alive. Zero registers at x00 in each bank. SFRs exist only in bank 0. Table 6-6 address mapping:<br>- byte direct, pointer register and shift count: bank = PSW 9-8;<br>- word/dword direct: pair = PSW bit 9, odd or even bank chosen by A0;<br>- a 16-bit EA below 0x0400: bank = A9-A8 | FACT: HWREF §6-5.3, Table 6-6. FACT, run: production code at CBR2 `9:4259` (`stw R2c,R23`) writes 0x0122 in bank 1. A shim that ignored this corrupted the ASP and went to PC 0x0101 | Every direct-register site in `cpu.rs` gains `rmap(r, width)`; `resolve()` gains the operand width. `bus.rs` zero registers. `Bus::second_byte` loses its "odd internal word" path | 90 |
| C5 | Flag changes:<br>- MUL clears V; ST is unpredictable after MUL.<br>- NORM sets N from the result.<br>- DIV sets N correctly.<br>- Signed DIV has its own V rule.<br>- Other timings are unchanged | FACT: SWMAN Tables 3-3/3-4 | `cpu.rs` `mul`, `div`, NORM, switched on `CpuKind` | 30 |
| C6 | Interrupt hold-offs. None is taken:<br>- during DI or EI;<br>- during POP, PUSHP, RET, RETEI or ROMBANK, or the instruction after;<br>- during a ROMBANK-prefixed CALL/SCALL, or the instruction after;<br>- during an ALT/SIGND-prefixed instruction;<br>- during a read of the master timer's low word, with listed exceptions | FACT: HWREF p.6-79 | `cpu.rs` `irq_holdoff` | 30 |

**Design.** Add `CpuKind::{I8061, I8065}` on `Cpu`. The 8061 path stays byte-for-byte as it is, and the existing tests guard that.

### 3.2 Memory and banking

| # | Delta | Label and source | Code | Size |
|---|---|---|---|---|
| M1 | Up to 16 external banks of 64 KB.<br>- Program bank = PSW.MB.<br>- Data bank (for an external operand reached indirect or indexed) = the low nibble of byte SFR 0x11.<br>- Stack bank = the high nibble of 0x11.<br>- ROMBANK overrides the data bank for one instruction.<br>- A taken conditional branch loads MB at its end.<br>- An unconditional branch, call or return switches the **fetch** bank at once; PSW.MB updates one instruction later.<br>- After POPP, the restored MB drives fetch only after the next branch.<br>- No rollover at 0xFFFF | FACT: HWREF §6-5.13.1-6 (pp.6-62 to 6-69) | `bus.rs`: a common low area plus `banks: [Option<Box<[u8; 0x10000]>>; 16]`, a fetch bank, the bank-select register, the expansion flag, and an access context (fetch, data, stack). `cpu.rs` `decode_at`, `read_a`/`write_a`, the branch tail of `step()`, POPP | 200 |
| M2 | Expansion is enabled by 0x0A bit 4. With it off, all accesses go to bank 8. Reset state: expansion off, 0x11 = 0, PSW 0x6000 | FACT: HWREF (enable bit, reset values). FACT, run: BBS4 `8:20bb ldb R11,11` sets data bank 1 and stack bank 1; `8:20be orb Ra,10` enables expansion. INFERENCE: "off" means everything goes to bank 8 | `bus.rs`, `periph.rs` 0x0A write path | in M1 |
| M3 | External RAM 0x0400-0x1FFF is common to all banks, except the device windows, which go in the X1 MMIO map:<br>- 0x0C00-0x0C9F;<br>- 0x0F00-0x0F7F;<br>- 0x1F00 and 0x1FFF.<br>RZASA also uses data-bank-1 0xF000-0xF4F5 as RAM | INFERENCE: HWREF Fig 6-25 note, and all 4 images run on that model. FACT, traced (`research/02-processors/8065/v2-groundwork/README.md` §g.1 #10, §h.1 #10): the banked families read and write the windows above as devices (CQAB1-53, CDAN6-33, RZASA-64; CQAB1-66 and RZASA-67 are INFERENCE that the rest of the page is RAM). What the devices are is UNKNOWN. RZASA clears data-bank-1 0xF000-0xF4C1 at boot (`8:218c`-`2194`); the init table at 1:925F (loop `8:2196`-`21b1`) also writes 0xF4F0-0xF4F5, above the cleared range; the RAM is used at run time; the bank-1 file holds 0xFF through 0xF4FF (FACT, RZASA-75) | `bus.rs` | in M1 |
| M4 | **Image loading.**<br>- 112 KB = 2 × 56 KB (each 0x2000-0xFFFF), banks 1 and 8, **file order varies**: [1, 8] for CDAN4/6 and CCAQA; [8, 1] for CQAB1/XDT2.<br>- 256 KB = 4 × 64 KB in order [0, 1, 8, 9].<br>- 56 KB single-bank 8065 (P3M): expansion is never enabled.<br>- The image's class is detected (§1.2), and an explicit bank map overrides detection | FACT: stubs plus the code-derived checksum. All 39 sum to zero under these orders; for the 112 KB files no other order does. The 256 KB order rests on four clues together, because the checksum alone allows several orders there; see conflict K7 | `Bus::load_rom`; `lib.rs` `machine_with_rom`; `eec-run.rs:91`; `ui/src/app.rs:734/744`; ROM export and remap at `session.rs:880/896/1395` (they must write slots back in file order from the bank map) | 120 |

**Bank detection rule (FACT for the parts, INFERENCE for the rule; see conflict K1).** Apply these tests in order:
1. The **boot bank (8)** is the chunk whose 0x2000 stub is `FF FA` followed by a jump that is not to itself. CDAN4 has `E7` (ljmp); CCAQA has `23 2B` (sjmp 232F).
2. **Bank 1** starts with the header `27 FE 0C 20`.
3. In 256 KB files, banks 0 and 9 both start `FF FA 27 FE`. They are told apart by content: **bank 9 carries the ASCII VID at FF06-FF7F** (FACT for all twelve 256 KB images, corpus survey; corpus clue 3).
4. Confirm the result with the code-derived checksum. This is strong for 112 KB files, where only the real order sums to zero. For 256 KB files it is weak: the checksum alone allows 10 orders for NGIC9 and 2 for RZA\* (FACT, corpus survey), so steps 1-3 do the work there.

Neither "slot order" nor "`FF FA E7`" alone is safe.

### 3.3 SFRs, timers, interrupts and on-chip peripherals

| # | Delta | Label and source | Code | Size |
|---|---|---|---|---|
| P1 | **42 SFRs at 0x00-0x23, chosen by access width.**<br>- byte@07 = timed A/D low; word@06 = timer.<br>- byte@11 = bank select; word@10 = HSO pending #1.<br>- 0x15/0x17/0x19/0x1D = LSI on read, LSO on write.<br>- Word references ignore A0. An LDB into a word SFR sign-extends.<br>- 0x1B is the CAM slots / watchdog-reset flag | FACT: HWREF Table 6-5 page image, §6-5.2 (p.6-14) | `bus.rs` `read8`/`read16`/`write16`/`peek16` (today `read16` is two `read8` calls; it must become width-aware below 0x24). A separate `Periph65` behind the same trait as `Periph` | 150 |
| P2 | **I/O status 0x0A, 8065 layout.** b0 CAM/hold full, b1 HSI potential overflow, b2 HSI available, b3 immediate A/D done, **b4 memory-expansion enable (the only writable bit)**, b5 HSO read full, b6 timed A/D done, b7 HSO hold full | FACT: HWREF Fig 6-33 / Table 6-21 (p.6-82) | `periph.rs` `IOS_*` (the 8061 `IOS_IN_SERVICE` = 0x10 collides with b4); `ui/src/machine.rs:701` | 30 |
| P3 | **40 interrupt sources, fixed priority 0-39.**<br>- Vector at `n:2010+2p` in the **current program bank**, so each bank carries its own table.<br>- Pending/mask pairs: word 0x10/0x12 (HSO codes 00-0F), byte 0x09/0x08 (I/O), word 0x14/0x16 (HSO codes 10-1F).<br>- Entry pushes the PC on SP and **clears I**.<br>- There is no in-service level.<br>- Pending and mask are not reset | FACT: HWREF §6-5.15 (pp.6-76 to 6-81), corpus `tables.md` §5b. FACT, traced (`research/02-processors/8065/v2-groundwork/README.md` §a):<br>- Vectored handlers: CDAN4, CDAN6, CQAB1 0-7, 9, 17, 18, 30, 39; CCAQA 0-7, 9, 17, 18, 30; P3M 0-7, 17, 18, 30, 31; RZASA 0-7, 17, 18, 30-34, 39; NGIC9/NGICA2Z 17, 18, 30, 31, 32.<br>- Not taken in a run: p9 in CDAN6, CQAB1 and 21 of 23 CDAN4 members (never raised); p18 in NGIC (masked); RZASA p34 (never armed); RZASA p31 without HSI0 edges (with them it also needs RAM byte 0x0374 bit 7, which is set only by the load-rise detector 0:3643 when the air-per-event word 0x01A6 steps up in run mode with a warm temperature input, so not with steady inputs; INFERENCE, README §h.2 #6, RZASA-h6-1, -h6-11); P3M p31 without a console. RZASA p32 is armed with no stimulus (INFERENCE).<br>- The rest go to a lone RETEI, or to `pushp; popp; retei` in RZASA and NGIC.<br>- Software nests: p17 runs EI in CCAQA, CDAN4, CDAN6, CQAB1 and NGIC; NGIC re-enables inside p30-32 with narrowed masks; RZASA p31-34 end `popp; ret`, not RETEI | `periph.rs` `irq` module, `irq_poll`/`irq_enter`/`irq_return`; the interrupt tail of `cpu.rs` `step()`; `CpuStats.interrupts` and `ui/src/machine.rs:290` (`[u64; 8]` becomes 40) | 180 |
| P4 | **Clock and timers.**<br>- Crystal up to 20 MHz; one state = 3 clocks.<br>- **Master I/O timer: 24 bits, ticks every 32 states.**<br>- Alternate 16-bit timer, with a degree mode from HSI2, reset by HSI3 or HSO; it has an overflow interrupt | FACT: HWREF Table 6-8 (p.6-25), §6-5.9.4. Crystal per module: UNKNOWN (K9) | `periph.rs` `TIMER_PRESCALE`, `timer: u16`→`u32`. **`STATES_PER_SECOND` becomes a runtime value per profile** (touches `engine.rs:24`, `harness.rs`, `session.rs`, UI `ROUTINE_POLL_STATES`) | 80 |
| P5 | **Watchdog.**<br>- A divide-by-16 counter clocked by master-timer bit 7: a window of 122,880-131,072 states.<br>- Serviced by referencing 0x05.<br>- The reset cause shows in 0x1B bit 6.<br>- Software can force a reset | FACT: HWREF Table 6-8, §6-5.17 | `periph.rs` `WATCHDOG_STATES`, `tick` | 25 |
| P6 | **HSO.**<br>- 32-slot CAM (30 usable; slots 30 and 31 reserved), auto-load and manual-load modes.<br>- Select, read and last-used registers.<br>- 4 event counters.<br>- 32 command codes that raise interrupts; codes 16-1F are free for software.<br>- HSO can start a timed A/D.<br>- 10 pins, or 16 with the expander | FACT: HWREF §6-5.9 (pp.6-33 to 6-46), Table 6-14 | `periph.rs` `hso_*`, `HSO_CAM_DEPTH`; UI CAM view | 400 |
| P7 | **HSI.**<br>- 8 inputs, 15-deep FIFO; IOS b1 means "3 or fewer free".<br>- A 50%-full interrupt.<br>- Edge/mode register 0x1A.<br>- 32-state resolution.<br>- HSI2/HSI3 have second functions | FACT: HWREF §6-5.8 | `periph.rs` HSI, `HSI_FIFO_DEPTH`, `io_status_value` | 120 |
| P8 | **A/D.**<br>- 16 channels, 10 bits, **174 states**.<br>- Immediate pipeline: command @04, result @04/05, done flag IOS b3.<br>- Timed pipeline: command byte @07, result @07/0F, done flag IOS b6, started by HSO.<br>- Arbitration table 6-17 is not transcribed | FACT: HWREF Table 6-8 note 6, §6-5.14 (settles corpus conflict C2; see K11). UNKNOWN: Table 6-17 | `periph.rs` `AD_STATES`, A/D state | 80 |
| P9 | **I/O-expander mode.**<br>- Low-speed serial input and output registers A-D (LSI/LSO) at 0x15/0x17/0x19/0x1D, up to 32 + 32 bits.<br>- Refreshed every 32 states through SCLK to an external decoder chip | FACT: HWREF expander section (pp.~6-49 to 6-52). FACT, run: **every banked image that was run (BBS4, XDT2, NGIC9A5, CBR2) uses it at boot** (§3.4). FACT, traced: CCAQA enables it at boot (`8:20b7`) but waits on no LSI value there; it reads LSI in the tick, in the p18 and p30 trees (LSI B, 1:6EC7) and in self-test task 0x38 (CCAQA-67, -68, -79). UNKNOWN: the external chip's response and the meanings of the LSI pins | A new `periph` section; a harness- and profile-settable LSI model; bench JSON | 120 |

### 3.4 First blocker: the I/O expander (FACT, run)

Every banked image (BBS4, CBR2, NGIC9A5) first stalls polling LSI_EXP_A (0x15) in this loop:

```
ldb Rx,R15; an2b Rx,[cal+..]; cmpb Rx,[cal+..]; je
```

The calibration mask is 0xE0 and the value 0x40, both in bank 1.

**Loopback test.** With LSI fixed at 0xFF, the images stall instead in a loopback test:
1. Write 0xE5 to LSO_EXP_A.
2. Expect `(LSI_A & 0x7F) == 0x65`.

**Echo model.** An "echo the low 7 bits, bit 7 = 1" model gets past both. That model is a guess that happens to pass. What the real expander chip returns is UNKNOWN. V2 therefore makes the LSI value settable per profile and per harness: echo is one option and a fixed pattern is another. Each choice is recorded in the session log.

**Traced (`research/02-processors/8065/v2-groundwork/README.md` §f H1-H3, §g.1 #6).**
- The echo model passes boot but hangs the tick in CDAN4, CDAN6, CQAB1 and RZASA. Each tick writes 0xE4 to LSO A and loops, with I = 0, until LSI A reads exactly 0x64 (FACT: BBS4 `1:6641`-`6660`, bank-1 bytes 0x5AC7 = 0xE4, 0x5AC9 = 0x64; CDAN4-66, CDAN6-33, CQAB1-16, RZASA-78). Under echo the reply is 0xE4, so the first tick never returns (INFERENCE from the loop bytes: CDAN4-67, CQAB1-64, RZASA-78).
- The rule LSI A = (LSO A & 0x7F), with bit 7 set unless (LSO A & 0x84) = 0x84, meets every LSI A check the family notes list (the tick, boot and handshake checks) in all eight traced families. INFERENCE (CDAN4-67): it rests on the walks having found every LSI A read. Two reads are not covered: CCAQA's timed wait on LSI A bit 5 in self-test task 0x38, and RZASA's run-time expander reads in the HSI tree.
- CCAQA does not poll LSI at boot. Its expander accesses are in the tick, in the p18 and p30 trees (LSI B, 1:6EC7) and in self-test task 0x38 (FACT, CCAQA-68, -79).
- In CDAN4, CDAN6 and CQAB1 (`8:21c6`) and NGIC9 and NGICA2Z (`8:21F3`) the boot loopback (0xE5 → low 7 bits 0x65, no timeout) runs before EI, ahead of the background E0/40 poll. Which loop a run stalls in first depends on the LSI value (FACT, CDAN4-64, CDAN6-88, CQAB1-51, NGIC9-27, -76, NGICA2Z-73; the loop bytes at `8:21c6` are identical in BBS4 and JJE1, and XDT2 differs only in the call target, `8:2ec2` for `8:30a4`).

- **LSI D (Hx-D, built in V3d).** LSI D reads back the low 7 bits of the LSO D byte written; B and C read 0. NGIC9's background task 8:CDDF calls the expander check 8:D146 when cal byte 1:34BF = 3 (the listing writes it 834bf; the read is in data bank 1): it sends LSO A = 0x70 and LSO D = 0x10 (8:4E17) and loops with no limit until `LSI_A & 0x7F` = 0x70 and `LSI_D & 0x7F` = 0x10 (8:D153-8:D181). With LSI D = 0 the background task list at 1:84B4 stops at that entry, and the tasks after it (among them 8:AC43, which clears the stalled flag R7D bit 7) never run. GW's Hx-D families (RZASA, ATAFF, PYAF2, N9XJ6, N9XL1) need the same echo (FACT for NGIC9: dantob's listing and a run).

**P3M.** P3M never enables expansion and does not hit this stall.

### 3.5 Companion chips: DUCE, HLOS, CART and EBC

| # | Delta | Label and source | Code | Size |
|---|---|---|---|---|
| X1 | **Windows.**<br>- 81C65 (RAM / CART / DUCE): CART at 0x0900-0x093F, DUCE at 0x0940-0x097F.<br>- 81C66 (RAM / EBC / DUCE): EBC at 0x0900-0x093F, DUCE at 0x0940-0x097F.<br>- Alternate masks move them to 0x0F00-0x0F3F and 0x0F40-0x0F7F.<br>- **The tested images use the alternate windows:**<br>  - BBS4 makes about 4,000 writes to the DUCE window (0x0F40-0x0F6F); the images also touch the CART/EBC window 0x0F00-0x0F1F.<br>  - CBR2 makes about 12,700 reads in 0x0C80-0x0C9F; that device is UNKNOWN | FACT: HWREF memory map (hwref.txt (regenerate with pdftotext from research/10-sources/8065/) lines 1138-1147; ch.15 address table); FACT: shim runs | A **per-image MMIO map** in `bus.rs` (not the fixed `EXT_IO`), with an access log for registers that are not modelled. Windows are declared by the profile and discovered by the V2 census | 60 (stubs) |
| X2 | **DUCE.**<br>- 8 programmable PWM outputs.<br>- Serial outputs for variable-force solenoids (VFS).<br>- Overvoltage cut-out | FACT: HWREF p.327, ch.17 | Outputs into the plant profile (`[plant]`) | 150 |
| X3 | **HLOS.** HLOS is Ford's hardware limp-home mode.<br>- The DUCE's HLOS count register is a second watchdog: "default the circuits to the HLOS mode In case software fails to write to the HLOS count register within the HLOS count timeout period".<br>- In HLOS the chip drives "HLOS ISC" and "HLOS INJ PW", timed from the PIP rising edge | FACT: HWREF p.410 (hwref.txt (regenerate with pdftotext from research/10-sources/8065/) l.24354), ch.17 (l.23838-23899). UNKNOWN: the timeout value in use | A countdown plus an HLOS fault state in the DUCE model; exposed to `faults.md` | 60 |
| X4 | **EBC (SCP network controller)** | FACT: HWREF p.298 states its role. **The register map is UNKNOWN**: Chapter 18 is missing (p.441) | A stub that accepts transmits, never receives, and logs everything. The real model waits until the map is reverse-engineered from strategy accesses after V2 | 60 stub / 600+ real |
| X5 | **EEPROM / flash.**<br>- 87F66: 56 KB, with bank-select inputs and a 4 KB shadow at 0x2000-0x2FFF.<br>- The images write to bank 1 at E002/E003, and CBR2 also to F000-F009 | FACT: HWREF part list. INFERENCE: the E002/E003 writes are presence or flash-command probes. FACT, traced: CBR2's F000-F009 writes are the start of the boot clear of data-bank-1 RAM 0xF000-0xF4C1 (`8:218c`-`2194`; M3; RZASA-75), not probes. A static scan of the 39 public EEC-V images found no flash erase/program routine in them; the E002 code is a RAM-presence probe (INFERENCE, static; `research/06-diagnostics/scp-flash/tools/README.md`). UNKNOWN: the reflash algorithm, which the scan suggests the flashing tool supplies | ROM stays write-protected; writes are logged by (bank, address) in `Bus::write8` and `BusStats` | 15 |
| X6 | **KAM.**<br>- The whole register file 0x24-0x3FF is keep-alive.<br>- External KAM is per module | FACT: HWREF §6-5.3. UNKNOWN: the EEC-V external KAM range | `harness.rs:91` `A9L_KAM`, `key_cycle`, `session.rs:239/944` `kam()`, `eec-run.rs:98`. KAM comes from the profile | 30 |

### 3.6 Diagnostics

**EEC-IV today.** The emulator reads EEC-IV self-test output on the STO pin (`src/sto.rs`), 2- and 3-digit pulse codes. DCL/CART (the RS-485-class streaming link on some late EEC-IV modules) is modelled for 8061 images since this plan was written: the CART (`src/cart.rs`) and the DCL host and client (`src/dcl.rs`), fitted only by the session's `dcl_attach`, for a strategy whose ledger has a `[dcl]` profile (X1L and CBAZA; [dcl.md](./dcl.md)). Without it the CART window reads as plain RAM. It is not routed on the 8065 path (P3M uses page 0x0F00; `research/05-hardware-io/io-timing.md` §9.2, D19).

**EEC-V.**
- **OBD-II.**
  - FACT, fordscorpio eecv raw text: "The EECV has fully implemented the OBDII diagnosis system (although there is no MIL or Check Engine light)".
  - BOB's engine computer uses pins 13, 15 and 16 for the diagnostic connector (FACT, 24vlooms).
  - A US 104-pin chart labels them "Data Link FEPS", "Data Link (-)" and "Data Link (+)" (FACT, `evidence/eec-v/dl3/`).
  - INFERENCE: on BOB these are SCP+, SCP− and FEPS (the flash-programming line).
- **SCP.** SCP is J1850 PWM at 41.6 kbit/s (FACT, the web sources cited in the cpu survey: Electronic Design, pinouts.ru, fordmods).
- **Second bus.** The Scorpio alarm module reports "via the Standard Company Protocol (SCP) or IS0 9141" (FACT, Scorpio '95 manual 33-03). So both buses existed on the car.
- **No on-chip serial on the 8065.**
  - The 8065 has no on-chip UART or SCP (FACT, HWREF).
  - CART sits on the 81C62/81C65 and EBC on the 81C66.

**Plan.**
- **D1, codes from RAM.** Read trouble codes, freeze frame and live values straight from RAM and KAM, through the session. This is the same approach `sto.rs` takes with STO today.
  - It needs each strategy's code-table address, which the workbench finds and the ledger records.
  - It works without the EBC.
- **D2, a real network session.** Add an EBC model and a J1850 PWM framing layer, so a real tool or an `eec-bench` command can send mode 01/03/04/09 requests. This is blocked on the EBC register map (X4).
- **Mk1 Mondeo.** It is EEC-IV with DCL/CART. Today's STO path covers its self-test codes; its DCL live data needs a `[dcl]` profile in its strategy's ledger (the CART model exists, [dcl.md](./dcl.md)).

### 3.7 Immobiliser (PATS)

**Behaviour (FACT, Scorpio '95 manual 33-03, 11/97):**
- PATS uses a separate module with a transponder key.
- If the module gets a wrong code, "the engine will not crank".
- The key limits are 16 keys before the 1998 model year and 8 after.

**What it disables (FACT, fordscorpio pats raw text):**
- "PATS disables all of the EEC V engine management, and on some models the starter as well".
- Its flash-code table includes "1:6 Faulty link between PATS module and EECV".

**Non-PATS variants.** FACT, 24vlooms: there are separate pin numbers "for vehicles not equipped with PATS". INFERENCE: non-PATS BOB engine computers exist.

**The Mondeo.** PATS pins exist on the Mk1 1.8 EEC-IV, from about 1995 (FACT, Autodata table in the engine-physics scratch). For the V6 this is INFERENCE.

**What the public images do** (FACT, ROM addresses; the full trace is [`research/06-diagnostics/pats.md`](../../../research/06-diagnostics/pats.md)). There are three designs. In every one, a flag in the engine computer stops fuel (or all PIP processing). So the engine computer itself must accept the key, unless its ROM or RAM is changed:

| Family | Link | On/off | Immobilised flag and effect | DTCs |
|---|---|---|---|---|
| NGIC9 (9 images), NGICA (22VA) | Challenge/response on a dedicated pair: RX HSI4 (falling edges, 467-521 counts = 0, 934-1043 = 1), TX HSO channel 0x0F. The key and pairing are in a serial EEPROM at 0x0C80-0x0C8A | cal byte 1:20C3 = 01 in all 10 | `R9E.b6`: the PIP handler (8:3539) drops every edge, so no spark and no fuel | P1269/P1260/P1259, from self-test step 4 only |
| RZASA (MPON), RZAU1 (CBR2) | Bit-banged serial line to the key transceiver: TX HSO channel 0x0A, RX 0x0C8C bit 1, CRC-16 0x8408/0x3791. SCP only reports the state (`41 93 06`) | always on | `0x1510.b7`: cuts the injectors (0:5780), drops output bit `R54.b0` (INFERENCE: starter relay) and sets the bank-9 limit input 0x1045 to 0 | eight B-codes, no P1260 |
| CDAN4 (23), CDAN6 (JJE1), CQAB1 (XDT2) | SCP through the EBC: query message 0x28 (header 43 97), and the PATS module's in-frame response (7F = OK) is read from EBC register 0x00 | three code bytes; 01 only in the 15 F6ZF/F7ZF Mustang images | `RA4.b0`: cuts the injectors (1:7B30) and the fuel pump (8:EBB0) | P1260, U1451 |
| CCAQA (A4X2, VML0) | no PATS code | n/a | n/a | n/a |

FACT: the VID byte 9:FF13 (1:FF13 on 112 KB images) is 00 in every image with a VID block. No PATS logic reads it, so it is not a switch. The CDAN design is the one Ford's CDAN2 strategy book describes (function read to target 97h, P1260/U1451, SW_ANTI_THFT, a 1 s run limit).

**The BOB.** There is no BOB image, so its link stays UNKNOWN. INFERENCE: a 1996-98 BOB "with separate PATS Module" whose module flags a "faulty link between PATS module and EECV" is closest to the CDAN design. Whether European modules use SCP is UNKNOWN. Whether 1998-on modules pair IDs with the engine computer is UNKNOWN for the BOB. NGIC9 (2000-02) does pair, through its serial EEPROM.

US "Type A/B" behaviour (validation during about 1 s of cranking) is a web summary from a US source. Nothing shows the European car follows it. The CDAN code agrees with it: the immobilise timeout is 0x400 ticks, which is 1.0 s if the crystal is 18 MHz (INFERENCE).

**Plan. There are four routes, cheapest first.** The concrete addresses per family are in pats.md §1.10, §2.5 and §3.6.
1. **(a) A non-PATS variant.** CDAN4 FTE1, LJC1, GLS0, HDD0, JJT0, NYC0, RCX5 and SPP5, CDAN6 JJE1 and CQAB1 XDT2 have PATS switched off, and CCAQA has none. These need nothing. NGIC9 and RZASA have no such variant.
2. **(b) Set "PATS OK" at runtime** (`[machine] pats_state`):
   - **RZASA/RZAU1:** hold `0x1510.b7`=0, `[0x1045]`=0x80 and `R54.b0`=1. Reset clears all three to 0.
   - **CDAN Mustang images:** force every read of `[0x08E4]` to 0x7F, and give the callback's effect when message 0x28 is queued. Alternatively, KAM state `[0x08E2]`=1 never immobilises.
   - **NGIC9:** after boot init, set `0x11F3 |= 0x80`, `[0x0206]`=0 and `R9E |= 0x80`. Re-apply it continuously, because the run-then-stop re-challenge (`[0x0222]` ≥ 0x3C) clears `R9E.b7` again.
3. **(c) A calibration or code switch.**
   - **NGIC9/NGICA:** 1:20C3 01 → 00 (file offset 0x120C3), then rebalance the code checksum by 0x0100 or accept P0605. This is the cheapest NGIC9 route.
   - **CDAN Mustang images:** 1:8597, 1:7B2C and 8:23AC 01 → 00, then restore the checksum.
   - **RZASA:** there is no switch. The untested static patch makes the SET helper jump to CLEAR (`20 13` at CBR2 1:B787, MPON 1:B817).
   - Bank-1 edits are made to the file before load, because the session edits bank 8 only.
4. **(d) Emulate the module.**
   - **NGIC9:** answer the PCM's own expected response `[0x0216]:[0x0214]`, 24 bits MSB-first on HSI4, from an EEPROM whose byte 0x104 reads paired (b7=1, b5=0).
   - **CDAN:** complete the 0x28 frame with IFR 0x7F. This needs the EBC model and priority-17 interrupts.
   - **RZASA:** needs the transceiver protocol and probably the transponder cipher.

**Every NGIC9 route** needs the EEPROM busy bit `[0x0C8A].b3` to read 0. The boot spins on it with interrupts off (8:F3F2).

**Capability.** PATS is a profile capability (`Capability::Pats`). Its effect on the plant is that there are no injector pulses. On NGIC9 there is also no spark, because PIP is dropped. RZASA also drops an output bit, which is probably the starter relay.

**Hard stop.** PATS is the only vehicle feature in the targets that can stop the engine outright (INFERENCE). The others in §3.8-§3.9 set codes or select failsafes.

### 3.8 Ignition and crank sensing

**BOB, FACT (fordscorpio 24vlooms and eecv, raw text):**
- **Wiring.** The DIS module (A23) reads the crank sensor and connects to PCM pins 23, 48, 49 and 50:
  - pin 49 is PIP;
  - pin 50 is "used to detect intermittent ignition system faults" (IDM-like);
  - INFERENCE: pins 23 and 48 are SAW and its return.
- **SAW timing.** The PCM sends SAW, and the EI module behaves like this:
  - it uses the last SAW for a missed one;
  - after 5 missed SAWs it fires on the **PIP trailing edge at 10° BTDC**;
  - it returns to normal "after three successive SAW signals".
- **Cam sensor.** Pin 76, "a reference point for the number 1 cylinder".

**So:**
- The BOB engine computer sees **PIP, SAW and IDM, not the crank sensor**.
- `ignition-edis.md` carries over unchanged, with three additions to E2:
  - a recovery count, default 3;
  - a second, independent source for the LOS entry count of 5 (`research/05-hardware-io/edis*` does not cite fordscorpio, checked by grep);
  - a data point on the PIP edge used in LOS, from one enthusiast site. This does not settle the plan's open question.
- A cam-sensor line is added to the profile.

**General EEC-V.** Some EEC-V engine computers read the 36-1 crank wheel themselves and drive the coils directly:
- FACT for the 1995-2001 Ranger 4-cylinder, per Wikipedia.
- INFERENCE for the 1996-on 4.6 V8, i.e. the 13 V8 members of CDAN4. Not sourced in this survey. Ten of the 23 public CDAN4 members are V6 builds (FACT, CDAN4-75; §10 q13). The workbench will confirm it by finding a 36-1-rate HSI input.

That case needs `IgnitionKind::Integrated`:
- 36-1 tooth edges on an HSI input. At 6000 RPM that is about 290 µs between edges. INFERENCE: the 15-deep HSI FIFO copes.
- A cam pulse on another input.
- Coil drivers on HSO outputs.

Integrated ignition is **not** needed for BOB. For the Mk2 Mondeo V6 it is UNKNOWN.

### 3.9 Other vehicle I/O (INFERENCE: all of these degrade the engine rather than stop it)

| Feature | On BOB | If unmodelled | Minimum model | Plan that owns it |
|---|---|---|---|---|
| Sequential injection with a cam sensor | yes (FACT, pin 76; six injector pins) | batch-fire fallback or a P0340-class code | one cam pulse per cycle | `ignition-edis.md` E1 geometry, profile |
| Misfire monitor | yes (web summary) | with perfectly even PIP, nothing is set | per-cylinder torque that varies crank speed; optional tooth error for profile learning | engine physics; `ignition-edis.md` E1/E2; `faults.md` §2.7 `Component(Coil(n))` |
| Downstream oxygen sensors, catalyst monitor | two catalysts (FACT); sensor count UNKNOWN (4 is INFERENCE) | catalyst reads as "good", or no-activity and heater codes | λ through an oxygen-storage filter; heaters as loads | engine physics; `faults.md` §1.4 |
| EGR | yes (web summary) | codes, monitor fail | flow follows duty cycle; feedback sensor (EVP or DPFE, UNKNOWN which); a dilution term | engine physics |
| EVAP | monitor listed; hardware UNKNOWN | codes | purge output, a λ term | engine physics; workbench |
| Automatic gearbox | yes (FACT: TSS, TOT, five solenoids, range switch) | failsafe gear, codes | range ladder, TOT thermistor, output-speed HSI, solenoid loads, line pressure (DUCE PWM or VFS, UNKNOWN) | engine physics (vehicle model) |
| Variable resonance intake | yes (web summary) | none | an output, plus an optional VE step | engine physics |

### 3.10 Electronic throttle (ETC)

- Not fitted on either target. BOB has an idle-speed valve on pin 83 (web summary). The Mondeo 1.8 has an idle-air valve (FACT, Autodata).
- ETC came only on late EEC-V (INFERENCE).
- No work is planned for it. If an ETC image is ever a target, it becomes a plant feature: a throttle motor output and two position inputs. Which output drives the motor is UNKNOWN.

### 3.11 Tooling built on the 8061 address model

| # | Delta | Code | Size |
|---|---|---|---|
| T1 | Addresses become `(bank, addr)`, written `8:2155` in the CLI, the session and the UI listing. The ledger file writes them `"8:0x2155"`, its one canonical address form (ledger-format §2.2), and its JSON form returns them as written. On single-bank images they stay plain | `session.rs`, `bench/`, `eec-dis.rs`, UI listing | 80 |
| T2 | The identity walk covers 40 vectors in every bank and follows ROMBANK branches. Strategy id = hash of the reached code over all banks; calibration id = hash of the rest | `identity.rs` (vector walk l.449, SP l.755) | 120 |
| T3 | Table hooks scan per bank. A recorded lookup carries the data bank it was read through (0x11 or the ROMBANK prefix) | `tables.rs` `rom_bytes`/`find_hooks` | 50 |

---

## 4. Reference images for bring-up

All are FACT (from the survey and checksum) unless marked.

| Order | Image | Why | Oracle |
|---|---|---|---|
| 0a | `research/09-calibrations/roms/test-programs/sfr-0x100/0x100_v001.bin`, `0x100_v002` | Switches to 8065 mode at 0x2204; small; exercises the SFRs, register banks, BANKn and RETEI with no external banking | The logged results from real P3M and VILE modules (`.xls`), plus the SAD listing beside it |
| 0b | `research/09-calibrations/P3MA/roms/P3M.bin` | A single-bank 56 KB 8065 image. Never enables expansion. The only one of 113 that fails `eec-run` | The full health verdict, making 113 of 113 |
| 1 | `…/CDAN4/roms/BBS4.BIN` (112 KB, file order [1, 8]) | The smallest real layout. The first 8065-only opcode on its static path is at `8:2155` (`ROMBANK 1; call B393`), after 514 instructions that decode as 8061 code. They do not execute correctly on the 8061 core: the run goes wrong at step 3-4 on the stack pointer (K17). Its interrupt stubs jump from bank 8 to handlers in bank 1 (PUSHP/POPP/RETEI). It has 22 sibling calibrations plus CDAN6 for differential tests, and the most public definitions (an XDF that is not re-verified, Binary Editor, EEC Editor) | Its own checksum routine at `8:945B` must sum bank 8 2000-FFFF plus bank 1 2000-FEFF to 0 |
| 1b | `…/CQAB1/XDT2.BIN` (112 KB, file order **[8, 1]**) | Tests the loader's detection on the reversed file order | Same checksum oracle |
| 1c | `…/CCAQA/A4X2.BIN` | Its reset stub is `FF FA 23 2B` (sjmp), not `E7`. Tests the detection rule | Checksum. No BANK1-3 runs in reachable code in any family; the census decoded inline-argument bytes (FACT: `research/02-processors/8065/v2-groundwork/README.md` §g.1 #11; CCAQA-80, CDAN4-81) |
| 2 | `…/dantob/NGIC9/12AF_NGIC9A5.256k.bin` (256 KB, [0, 1, 8, 9]) | The first four-bank target. The best documented: dantob publishes a commented SAD disassembly and directives. Code is in banks 0 and 8, calibration in bank 1, the VID at `9:FF06`. Nine sibling calibrations share identical code banks | Directives: `subr 82000 reset_entry_point`, `FIXSUM` at `1:2004`, `CALID` at `1:200A`, the VE table at `1:2132`, the VID at `9:FF06`. The checksum routine is at `0:450C` |
| 3 | `…/mercury64/RZASA/CBR2.bin` (actually RZAU1 by its VID; [0, 1, 8, 9]) | The only image whose code spans all four banks. Interrupt handlers are in bank 0. Its scheduler is a dual-stack dispatcher at `8:3018`-`3058`. It uses odd word-direct bank selects at `9:4259` | Unit tests at those two sites; checksum |
| avoid | `…/RZASA/MPON_200601b3b2.bin` | The VID was edited by a tuner ("Decipha@EFIDynoTuning.com"). It still sums to zero, but whether it is stock is UNKNOWN | — |

**Gaps in the corpus.** eecanalyzer has more multi-bank folders that were not imported:
- CRAI8, CRAIC, CRAJ0, CVAE7, CVAF1, KMAK6, RVAF3, RVAFB, RYAF0, RYAK1, RYAL0, VHAF7 (FACT, listing);
- their sizes are not verified;
- they would add 216/224 KB layouts (INFERENCE);
- they are US strategies, so they add no European coverage.

Importing them belongs in V3. **Done in V3e (2026-11-25):** 24 images of CRAJ0, CVAE7, CVAF1 (13 more), KMAK6, RVAF3, RVAFB, RYAF0, RYAK1 and RYAL0 are in the catalogue with 8 new ledgers. They were 216 KB dumps (banks 0, 1, 9, 8 in 56, 48, 56, 56 KB slots), and two CVAF1 images were 224 KB (four 56 KB slots); each is padded to 256 KB in bank order [0, 1, 8, 9] as RUTH was (FACT: each then loads by detection with a zero code checksum and an ok identity). CRAI8 (BAI2, a cut 256 KB dump), CRAIC (FAU2, a shifted boot bank) and VHAF7 (XLE8, no balancing bank order) are not imported (`research/09-calibrations/roms/public/skipped.tsv`).

---

## 5. Phases

Every phase keeps the EEC-IV regression intact. All existing tests pass unchanged, and the 112 public EEC-IV images give the same `eec-run` verdicts and traces with `CpuKind::I8061`.

| Phase | Delivers | Proof |
|---|---|---|
| **V1. 8065 ISA and banking: a reference image's reset path runs** | C1-C5, M1-M4, P1 (the SFR map and width dispatch only), P2, and a `CpuKind` detector. Interrupts stay off, as in the scratch shim (about 250 changed lines over `cpu.rs` plus a banked bus); C6 moves to V2 with interrupts | 1. `0x100_v001`/`v002` reproduce the logged P3M results.<br>2. The loader maps all 39 images and P3M by the §3.2 rule. The code-derived checksum sums to 0 for 39 of 39 in a Rust test, and XDT2 and CCAQA are detected correctly.<br>3. BBS4, XDT2, NGIC9A5 and CBR2 run from reset through banking to the expander poll. There is no illegal opcode and no PC outside code, as the scratch shim already showed.<br>4. Unit tests: BBS4 `8:2155`/`217d` (ROMBANK calls); CBR2 `9:4259` (odd word-direct writes 0x0122 in bank 1, and the ASP is untouched); CBR2 `8:3018`-`3058` (ASP, stack bank 1, RETEI with ALT).<br>5. P3M runs 10M instructions without a watchdog reset or illegal opcode. It runs its main loop, as the shim showed (BANK0 and EI about 23k times each) |
| **V2. Peripherals: the strategy reaches its background loop with interrupts running** | P3-P9 (interrupts, timers, watchdog, HSI, A/D, HSO CAM, a settable expander), C6 (interrupt hold-offs), X1 (per-image MMIO map with logging), X3 (HLOS countdown), X4 (EBC stub), X5 and X6 | 1. **P3M passes the full `eec-run` health verdict: 113 of 113.**<br>2. All 39 EEC-V images pass an 8065 health verdict over 2M instructions: no illegal opcode; no watchdog reset (0x1B bit 6 clear); watchdog serviced; HLOS never entered; and **the interrupt sources of the V2 oracle** (`research/02-processors/8065/v2-groundwork/README.md` §f, FACT):<br>  - **HSO:** p30 (code 0x16) taken in every image, with no stimulus.<br>  - **HSI, CCAQA, CDAN4, CDAN6, CQAB1, RZASA** (and P3M): p18 (HSI0) taken under harness HSI0 edges, proved by the p18 entry count, since no RAM write is unique to it.<br>  - **HSI, NGIC9 and NGICA2Z:** p18 never taken, even with HSI0 edges (its mask bit is never set), and the HSI FIFO drained inside p30.<br>  - **Timer:** none; no image enables a timer interrupt.<br>  - CDAN4, CDAN6, CQAB1 and RZASA need LSI A = 0x64 after LSO A = 0xE4, or the tick never returns.<br>3. BBS4's checksum at `8:945B` runs in the emulator and does not take its failure path (`incb R44`). The same holds for NGIC9 `0:450C`. If the checksum is not reached in V1, this becomes a V2 proof. NGIC9 `0:450C` runs only after a diagnostic service 0x31 request (routine 0x81); the proof harness must inject it, because the X4 EBC stub receives nothing. The service task `0:22E1` (stub `8:FCA0`, in the default task list at 1:84B4) does nothing unless R99 bit 7 is set (NGIC9-22). It reads the companion window by word at 0x0F02: byte 0x0F02 is status, byte 0x0F03 is data. While 0x0F02 bit 5 is set it copies one data byte per read into the buffer at 0x0D18 (bit 7 set with bit 6 clear starts a request; bit 7 clear with bit 6 set marks its last byte), and only then parses the buffer at `0:231C`. When bit 5 is clear it returns at `0:22EC` or `0:2305`, so a request written to 0x0D18 alone is never parsed (FACT, traced: NGIC9A5 `0:22E1`-`0:2318`). So the harness presents the request at 0x0F02-0x0F03: byte 0 = 0 (selects `0:2797` through 1:81D2), byte 2 = 0x31 (looked up in 1:844A; entry 1:8465 = 31 95 2D), byte 3 = 0x81 (read at `0:2D9D`; NGIC9-11, NGICA2Z-56). FACT (v2-groundwork README §g.1 #7; NGICA2Z-56): the request is accepted only while byte 0x0B79 is neither 0 nor 2, sets byte 0x0D42 bit 7, and the self-test then also needs R7D bit 7 (`0:2db3` → `0:2e13` → `0:3896` → `0:38c6` → `0:3d28 call 450c`). INFERENCE: a plain run does not reach it (NGICA2Z-79). P3M's checksum (`8:32F4`) runs at key-on only when A/D channel 11 (word 0x03A4) reads below 0x8BC0, or Re2.1 is set (`8:482F`, by INT command 0x25); with channel 11 high (v2-groundwork §f H11) and no INT command 0x25 (Re2.1 clear) it does not run (FACT, P3M-70, -89).<br>4. The CBR2 dispatcher loop at `8:3055` runs repeatedly, and the tasks it starts run with I = 1. FACT: `8:3055` itself runs with I = 0 (DI at `8:3050`); I = 1 holds in the tasks, after RETEI ALT, and for the one NOP at `8:304F` (RZASA-79).<br>5. A census lists the companion windows each image touches. It is the first step towards the EBC register map |
| **V3. Identity, tables and discovery on banked images** | T1-T3; `eec-dis` with banks and 8065 mnemonics; workbench commands with `bank:addr`; ROM export and remap in file order; import of the remaining eecanalyzer folders | 1. The nine NGIC9 images give **one** strategy id. This is INFERENCE because the code banks are byte-identical, but it is checkable. NGICA2Z gives a different id, and CBR2 and MPON differ.<br>2. On NGIC9A5, `tables.rs` records a 2-D lookup at `1:2132` (dantob's VE table) with the right data bank.<br>3. `eec-dis` output for NGIC9A5 matches dantob's `NGIC9_lst.txt` (fetched into the corpus first) at the reset path and the vector stubs.<br>4. A remapped and exported BBS4 reloads to the same banks and still passes its own checksum after the FIXSUM-style fix-up |
| **V4. Plant and EEC-V I/O** | Profile fields: crystal and states per second, LSI model, MMIO windows, KAM range, `Capability::{Pats, Obd, Hlos}`. EDIS-6 with SAW recovery and a cam line (with `ignition-edis.md` E4). `IgnitionKind::Integrated`. PATS routes (a)-(c). D1 codes from RAM. DUCE outputs. Downstream λ, EGR, gearbox inputs (with engine physics). A 104-pin pinout face | 1. One public EEC-V image (CDAN4 or NGIC9; which one depends on V3 discovery) runs on an engine profile, and its fired spark equals its own spark table via the lookup records. This is the same proof as E4 for ANY1.<br>2. If CDAN4 is integrated-ignition: 36-1 plus cam gives sync, spark and fuel. Removing the cam gives the strategy's own fallback.<br>3. Stopping the HLOS writes (a fault) puts the DUCE into HLOS, and the plant shows HLOS idle and injector pulse width.<br>4. D1 reads the stored codes of a public image after a fault, cross-checked against the strategy's code table |
| **V5. BOB and Mondeo targets, once dumps exist** | Load (with an explicit bank map if the dump tool's order is unusual); identity; a BOB profile (EDIS-6, cam, PATS route, four oxygen sensors if confirmed, gearbox, EGR, VRIS); a Mondeo profile on its own class (EEC-IV or EEC-V) | 1. The dump passes its own code-derived checksum.<br>2. The V2 health verdict.<br>3. Spark follows its own table on the EDIS-6 profile.<br>4. The engine starts and idles with PATS satisfied by route (a), (b) or (c).<br>5. Later: scope captures from a real BOB (EDIS E6) narrow the UNKNOWN parameters |

**Size (INFERENCE).**
- About 900 lines for "boots and runs the main loop" (cpu survey items 1-10, 16 and 21: C1-C6, M1-M4, P2 and the interrupt controller P3). That figure includes about 210 lines of interrupt code (P3, C6) whose 8065 behaviour has never been run, so treat it as a lower bound.
- About 2,500 lines through V3, before the real EBC/SCP and the plant work in V4.

**Order inside V2 (FACT from the runs, for the first two steps).**
1. The expander first, because every banked image stalls on it.
2. Then interrupts.
3. Then timers, HSO, HSI and A/D.
4. Then the DUCE/CART/EBC stubs.

---

## 6. How this fits the other plans

- **`definition-workbench.md`.**
  - Command addresses gain the `bank:addr` form (T1). The command log records the bank map and how it was detected.
  - Ledger entries carry the bank, spelled `"8:0x2155"` in the file (ledger-format §2.2). These
    fields do not go in `[plant]`. ledger-format reserves them:
    - PATS state address: `[machine] pats_state`;
    - code-table address: `[self_test] code_table` (already accepted);
    - LSI model: `[machine] lsi_model`;
    - MMIO windows: `[machine] mmio`;
    - KAM range: `[profile] kam` (one range until V4);
    - crystal: `[machine] states_per_second` (INFERENCE: V4 lists "crystal and states per
      second" as one profile field, and the emulator's timing is set in states per second).
  - The workbench discovery and probes are how V4 finds PATS, the cam input and the code table on a strategy with no definition.
- **Identity (workbench phase 1, `identity.rs`).** It becomes bank-aware (T2). Strategy ids for EEC-IV images must not change; the existing 53-id check in `research/09-calibrations/strategy-identity.md` is a regression test.
- **Table hooks (`tables.rs`).** Patterns are scanned per bank. A lookup's table base includes its data bank (T3). The README line "EEC-V images are not supported" is updated when V3 lands.
- **`ignition-edis.md`.**
  - BOB is an EDIS-6 user, so E1-E4 apply directly.
  - E2 adds the recovery count of 3 and records fordscorpio as a source for the LOS count of 5 and the PIP edge used in LOS.
  - E6's "BOA EDIS-6 scope capture" also covers BOB.
  - `IgnitionKind::Integrated` is added for general EEC-V.
- **Engine physics** (scratch design, `strategy-on-foreign-engine.md`):
  - per-cylinder torque for the misfire monitor;
  - λ per bank before and after the catalyst;
  - EGR dilution;
  - VRIS;
  - an automatic gearbox;
  - a BOB hardware file in the same "hardware/1" schema as `hardware-scorpio-boa-ema100.toml`: `module`, `[pats]`, `[cmp]`, `[ego]`, `[egr]`, `[transmission]`, `[intake]`, `[network]`.
- **`faults.md`.** New faults:
  - HLOS (module dead);
  - PATS link open;
  - cam sensor open;
  - downstream oxygen sensor stuck.

  `Component(Coil(n))` becomes the misfire stimulus.
- **`ignition-switch.md`.**
  - The starter path can run through a starter relay held by the engine computer or by PATS.
  - A `pats` input (valid key, none, wrong) joins the power layer. The ignition switch is built (branch `ignition-switch`), so the hook is a starter-enable on `power::Supply`, which the plant already takes from the key. It is gated where the key's starter is gated in `EngineSim` (`src/engine.rs`): `set_supply`'s Start edge, `run_mode`'s crank of a stopped engine, the starter torque in `physics` and `starter_overrun`. Each tests `ctl.supply.key.starter()` today and would also test the enable. PATS's other effect, no injector pulses (§3.7), comes through the strategy's own outputs, so it needs no plant gate (INFERENCE).
  - The PATS LED goes on the phase strip.
- **`pinout-view.md`.** A 104-pin face for EEC-V profiles. Its pin map is compiled from vehicle pin charts in `research/05-hardware-io/boards/eec-v/connector-104.md` (2026-11-21).
- **`strategy-engineering.md`.** The lifter decodes 8065 instructions (C2) and handles bank-qualified addresses. No other change.
- **`ui-polish.md` rules apply to everything here:**
  - No UI text mentions gaps, plans, sources or "not supported yet". `bus.rs:66`'s message becomes "Unsupported ROM size: {n} bytes" (ui-polish table), which then appears only for genuinely odd sizes.
  - Controls are gated on profile capability (`profile.has(Capability::…)`), never on a strategy name. A banked image with no engine profile shows the same disabled controls and tooltips as any other.
  - Bank prefixes appear in the listing and the CAM view only when the loaded image has more than one bank (shown by state, not prose).
  - Parameter provenance (FACT/INFERENCE defaults) lives in session and ledger output, not in UI prose (see K13).
- **`controller.md`.** No change.

---

## 7. Where a BOB dump would come from

1. **J3 port.**
   - **The corpus supports it:**
     - BS0 (J3-26) and BS3 (J3-24) are the 8065 bank selects (FACT, `research/11-j3-interface/j3-connector-and-electrical.md`).
     - "Ford only use the BS0 and BS3 bank select lines" (FACT, tunerpro forum, quoted there).
     - "The same J3 hardware serves the EEC-IV 32K, EEC-IV 56K, EEC-V 2-bank and EEC-V 4-bank layouts" (FACT, Moates F3v2, quoted there).
     - `procedures.md` §3 dumps each bank in test-equipment mode, and §3b is the field-proven Son of EECSucka EEC-V sequence. The J3 Bridge spec loops over banks for the 8065.
   - **UNKNOWN:** whether the Scorpio's 104-pin EEC-V module has a J3 edge. INFERENCE: likely, because the J3 tools above support EEC-V. The dump is paced by the reader's STB, so the 125 ns EEC-V STB minimum matters for live emulation, not for dumping (INFERENCE).
2. **Bank labels from dump tools.**
   - Son of EECSucka selects "(BS0, BS3) = (0,1) bank0, (1,0) bank1, (0,0) bank2, (1,1) bank3" (FACT, procedures §3b).
   - If BS0 and BS3 are bank-number bits 0 and 3 (INFERENCE), the tool's "bank0-3" are CPU banks 8, 1, 0 and 9.
   - Tools number banks differently. INFERENCE: this explains why public file order varies. The loader therefore identifies banks by content (§3.2) and never by file slot.
3. **Dealer reflash.**
   - The documented car was reflashed from ABAR0AC to ABAT0VX (FACT, pcmupdate), so the module is flash-based (INFERENCE).
   - Whether Ford's reflash files can be obtained, and in what format, is UNKNOWN.
4. **OBD / SCP read-out.**
   - The corpus has only a grade C pointer: eectuning.org threads on "EEC-V SCP reads" (`research/11-j3-interface/sources.md` S6).
   - Pin 13 is FEPS on a US 104-pin chart (FACT).
   - Whether a BOB strategy answers a memory read over SCP or ISO 9141, and under what security, is UNKNOWN.
5. **Second-hand modules.** A 95GB-12A650-Hx module bought and dumped through J3 is the most direct route (INFERENCE). FACT, 24vlooms raw text: "The 24V Cosworth engine uses the same Powertrain Control Module (PCM (EEC-V)) as the 16V engines". INFERENCE: a Scorpio 2.0/2.3 16V EEC-V image would be a close stand-in for the hardware, though not for the calibration.

---

## 8. Risks

- **No 8065 interrupt has run.** The scratch shim disabled interrupts. Interrupt bugs will show up as wrong timing rather than crashes. V2's proof requires interrupts from several sources for that reason.
- **Expander guesswork.** The LSI echo model passes boot by luck of shape, and hangs the tick in four families (§3.4). A wrong LSI value could hold a strategy in a degraded mode without crashing. Keep the value explicit in the profile and log it.
- **Unknown devices.** The EBC register map and the 0x0C80-0x0C9F device are unknown. A strategy that polls an EBC status bit will read back its last write, and could wait forever. The access log in X1 is what exposes this.
- **Crystal and timing.** HWREF caps the crystal at 20 MHz. Community claims of 24 MHz are unsourced, though NGIC9's own time constants imply 24 MHz (INFERENCE, K9). The emulator fixes 5M states/s (15 MHz). A wrong rate scales every HSO and HSI time. Make it a profile value and keep it UNKNOWN until a module is opened or its timing is measured.
- **No target image.** There is no BOB or Mondeo image, so V1-V4 are proven only on US and Australian strategies. European-specific hardware (PATS link, DUCE use, expander pins) may differ.
- **EEC-IV regression.** Width-aware SFR access and register mapping touch the hottest code in `cpu.rs` and `bus.rs`. Keep `CpuKind::I8061` paths unchanged and check that the 112 EEC-IV verdicts and traces are byte-identical.
- **Table-hook patterns.** T3 and V3 proof 2 assume the EEC-IV lookup-routine instruction pattern also appears in 8065 strategies. That is UNKNOWN: the routines may use ROMBANK prefixes or a new shape. If the pattern is absent, hook discovery has to learn new patterns from the V3 disassembly first.
- **Corpus definitions.** Public XDFs (CDAN4 "256k full binaries") may assume another file layout, so their addresses need translating (INFERENCE). Prefer code-derived oracles: checksums and SAD directives.

---

## 9. Conflicts between the reports, resolved

| # | Conflict | Resolution |
|---|---|---|
| K1 | The cpu survey detects bank 8 by `FF FA E7`. The corpus survey notes that banks 0 and 9 also start `FF FA`, and CCAQA's bank 8 is `FF FA 23 2B` | **The corpus rule wins** (§3.2): a non-self-jump stub, the bank-1 header, the bank-9 VID, then checksum confirmation. `FF FA E7` would fail on CCAQA |
| K2 | The targets survey says the CART/EBC and DUCE windows sit inside `EXT_IO` (0x0900-0x09FF), which is already plain RAM | The tested images use the **alternate windows 0x0F00-0x0F7F**, which are outside `EXT_IO`, plus an unknown 0x0C80-0x0C9F (FACT, runs). Windows are per image and declared in the profile (X1). The claim that they are "already plain RAM" does not hold for these images |
| K3 | The targets survey orders companion-chip side effects (HLOS, DUCE, EBC) second. The corpus deltas list the expander as "optional" (P1 #17) | **The runs win.** The I/O expander is the first stall in every banked image except CCAQA, which waits on no LSI value at boot or in the tick (CCAQA-68, -79), so it is required and comes first in V2. HLOS, DUCE and EBC follow |
| K4 | The corpus survey: "where 0x11 is set is UNKNOWN" | Resolved, FACT: reset value 0 (HWREF). BBS4 sets 0x11 = 0x11 (data bank 1, stack bank 1) at `8:20bb`, which is why unprefixed `[Rx++]` in the checksum reads bank 1 |
| K5 | NGIC9 bank 0: the cpu survey says slots 0, 1 and 3 hold only 40 vector stubs. The corpus survey puts the checksum routine at `0:450C` and sums all of bank 0 | Bank 0 holds code (FACT: the checksum routine was read out of it). The cpu survey's walk did not reach it. How bank 0 code is called was UNKNOWN (INFERENCE: computed calls). **Answered: §10 q9.** Twelve `rombank 0; call` stubs in the task table 1:84B4, dispatched by the computed push at `8:2632`, plus `8:AB27` (NGIC9-11, NGICA2Z-78) |
| K6 | ALT in CBR2: "×152" (cpu) against "×1" (corpus) | Not a conflict. 152 is **executions** in the shim; 1 is **static sites**. The ROMBANK "bank 14/15" hits in the static census are data decoded as code (INFERENCE) |
| K7 | The 256 KB order [0, 1, 8, 9]: the cpu survey calls it INFERENCE | Four corpus clues together support it: the bank-8 reset stub, the bank-1 header, the VID in chunk 3, and dantob's 1xxxx/8xxxx/9FF06 addressing. The J3 note "Ford only use BS0 and BS3" independently fits bank numbers 0, 1, 8 and 9. It stays INFERENCE for the order of banks 0 and 9, but a strong one |
| K8 | SCP bit rate: the cpu survey sources it; the targets survey says it is unsourced | It is sourced: 41.6 kbit/s J1850 PWM (Electronic Design, pinouts.ru, fordmods, as cited in the cpu survey) |
| K9 | Crystal: HWREF says 20 MHz maximum; the community says 24 MHz; the emulator uses 15 MHz | Make it a runtime profile value. The EEC-V value is UNKNOWN. HWREF's maximum is the only FACT. Update 2026-11-21: the images' own tick code and timing constants give 18 MHz for P3M and CCAQA (FACT) and CDAN4, CDAN6, CQAB1 (INFERENCE, strong), and 15-20 MHz for RZASA and NGIC9 (`research/05-hardware-io/io-timing.md` §1.3.1). Update 2026-11-22, replacing that range for RZASA and NGIC9 (`research/02-processors/8065/v2-groundwork/README.md` §d, §g.1 #13): NGIC9 and NGICA2Z hold two time constants, `8:E926` (NGICA2Z `8:E932`) `divw R40,7a12` and `8:52F9` `ml2w R24,431b`, that both assume a 4 µs tick, i.e. 24 MHz (INFERENCE, strong; NGICA2Z-66, -67), above HWREF's 20 MHz maximum. RZASA's tick table in use (281 / 2,250 ticks) is round at 18 MHz (INFERENCE, weak; RZASA-c6). Still open: a measured module is missing |
| K10 | Reset bank: corpus `08-emulator-notes/technical-notes.md` §4.3 says "UNKNOWN — use 0" | **Bank 8**: HWREF says so and all 39 images confirm it. The corpus note is wrong and should be corrected in a research edit |
| K11 | A/D time: 8.7 µs or 26.1 µs (corpus conflict C2) | 174 states, which is 26.1 µs at 20 MHz (FACT, HWREF Table 6-8 note 6). 8.7 µs was a table or OCR error |
| K12 | Corpus says 37 SFRs, and the odd word-direct bank access is an optional "Step D errata mode" (deltas P2 #23) | 42 SFRs (HWREF 6-14). Production code (CBR2 `9:4259`) relies on odd word-direct bank selects, so the Table 6-6 behaviour is **required**, not optional |
| K13 | `ignition-edis.md` (Risks) says non-FACT parameters are "shown as such in the UI". `ui-polish.md` l.36-37 forbids UI text about gaps or sources | **`ui-polish.md` wins.** Provenance goes into session and ledger output; the UI shows state only |
| K14 | Mondeo: the user believes it is EEC-V; the targets survey says Mk1 V6 is EEC-IV | Both may hold, depending on model year. Mk1 (before 08/1996) points to EEC-IV with EDIS-6 (web summaries, plus a doubtful date). Mk2 being EEC-V is INFERENCE. A real image decides it by size and reset stub (§1.2). Until one exists the plan covers both, and Mk1 needs no 8065 work |
| K15 | AMOK: the corpus calls it "EEC-V 2.9 24V". Its source URL reads "93gb-12a650-aa-1999-granada-scorpio…" | A 93GB prefix fits a late BOA EEC-IV better than an EEC-V (INFERENCE). **Do not treat AMOK as a BOB code** until a label photo or a dump settles it |
| K16 | BOB naming: EXIT (catch code) against ABAR0/ABAT0 (strategy) | Not necessarily a conflict. The corpus already pairs a catch code with a different strategy name (1GAA with GTAS4, `research/README.md:69`), so EXIT with ABAR0 fits that pattern (INFERENCE). EXIT is still an unverified corpus claim. ABAR0 is FACT for one car |
| K17 | First hurdle: the corpus survey says it is the ROMBANK at `8:2155`, after 514 instructions (static decode). The cpu run shows the unmodified emulator goes wrong at steps 3-4, when `ldw R20,176` sets the 8065 SP at 0x20 and the first call pushes through the 8061 SP at 0x10 | **The run wins.** The 514 instructions decode as 8061 code but do not execute correctly on the 8061 core; SP (C1) and bank select (M2) break it first. The static figure only measures how far the 8061 decoder reaches |

---

## 10. Open questions

1. **Expander.** What does the external I/O-expander chip return, and what do the LSI and LSO pins mean on any EEC-V module? Approach: the strategy's calibration masks (0xE0/0x40 in bank 1), plus a module teardown.
2. **EBC register map** (HWREF ch.18 missing). Reverse-engineer it from the V2 census of accesses to 0x0F00-0x0F3F.
3. **The device at 0x0C80-0x0C9F** (CBR2). It is not on the HWREF map.
4. **DUCE in use.** Chapter 17 is present but not transcribed. Transcribe it, then check the PWM channels the images actually program.
5. **Tables not transcribed.** Table 6-17 (A/D arbitration) and Table 6-16 (per-opcode prefix grid; the OCR is unreadable, so the prose rules are used instead).
6. **EEC-V external KAM range and HLOS timeout.**
7. **Crystal frequency** on any real EEC-V module.
8. **CQAB1.** Why do 7 ROMBANK sites target bank 0 in a two-bank image: data decoded as code, or a real bank-0 probe? **Answered 2026-11-22 (FACT):** data decoded as code. The `10 00` pairs sit in a data block at 1:2A80-2AC0, reached only by a walk that ignores the 4 inline bytes after `1:c90d rombank 8; call 2f42`. The one reachable `rombank 0` (1:93FB) is a data read in the memory-read diagnostic service, used only for addresses below 0x2000. CDAN4 and CDAN6 do read bank-0 ROM, at `1:9a80 rombank 0; ldw R34,[R0+8000]` on the KAM re-initialise path; what a two-bank module returns there is UNKNOWN (hardware). Evidence: `research/02-processors/8065/v2-groundwork/` CQAB1-54 to -56, CDAN4-83/-84, CDAN6-08.
9. **NGIC9 bank 0.** How is its code reached? **Answered 2026-11-22 (FACT):** through twelve `rombank 0; call` stubs at 8:FC8E-8:FCD0, which sit in the bank-1 background task table at 1:84B4, plus 8:AB27 in task 8:AA96. The checksum `0:450C` is state 0 of the bank-0 table 0:3C98 and runs only in the self-test started by diagnostic service 0x31 (routine 0x81). 8:FCAC runs only in a fourth task list chosen after diagnostic service 0xB1. Evidence: `research/02-processors/8065/v2-groundwork/` NGIC9-11/-12, NGICA2Z-56/-78.
10. **BOB identity.** Is EXIT the catch code for ABAR0 modules? Is AMOK EEC-IV or EEC-V? How many oxygen sensors? Is line pressure driven by DUCE PWM or VFS? Is there a J3 edge on the 104-pin module?
11. **BOB PATS.** The wire, the protocol, and the 1998-on ID pairing are UNKNOWN for the BOB, which has no image. The public images bound the answer to three Ford designs (pats.md): an SCP query to a separate module (CDAN, 1996-97), a discrete challenge/response with a serial EEPROM (NGIC9, 2000-02), and a key transceiver driven by the PCM (RZASA, 2003-04). INFERENCE: a 1996-98 BOB with a separate module is the CDAN kind. Still open for the public images: the NGIC9 serial-EEPROM part, the RZASA transponder cipher, the EBC register semantics, and the crystal.
12. **Mondeo Mk2 V6.** Is it EEC-V? Does it have a separate EDIS module or integrated ignition? What are its catch codes?
13. **CDAN4 ignition.** Is it integrated (36-1 into the engine computer) or EDIS (EDIS-8 on the V8 builds, EDIS-6 on the V6 builds)? Settle it by V3/V4 discovery. CDAN4 is not only the 4.6 V8: 10 of its 23 public members (GLS0, HDD0, HYY1, JJT0, JPA1, KZA1, NNC1, NYC0, RCX5, SPP5) are V6 builds, with `ldzbw R58,6` at 1:7063 and 1:7F76 where the V8 builds have 8, and firing order 1,4,2,5,3,6 (FACT). The answer may differ between the V6 and V8 builds (INFERENCE: the builds differ in the cylinder-count immediate and the firing-order bytes at 1:2E65). Evidence: `research/02-processors/8065/v2-groundwork/README.md` §g.1 #12; CDAN4-75.
14. **Read-out.** Is a memory read over SCP or ISO 9141 possible on EEC-V, and is it secured?

---

File: `evidence/eec-v/eec-v.md`. The repo was only read; nothing in it was edited or committed.