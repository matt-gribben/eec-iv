# Disassembly Toolchain — 8061/8065 / EEC-IV/V

**Goal:** Understand community tools that turn ROM dumps into annotated listings for strategy RE and emulator validation.  
**Cross-links:** [`../03-instruction-set/`](../03-instruction-set/), [`../02-processors/8061/`](../02-processors/8061/), [technical-notes.md](./technical-notes.md).

---

## 1. Landscape overview

| Tool | Type | Primary use | License | Maturity signal |
|------|------|-------------|---------|-----------------|
| **SAD** (Semi Automatic Disassembler) | C++ CLI (+ SADWIN GUI) | Cold-start + directive-guided disasm of EEC bins | Source public; “research not commercial tuning” note | v4.13 stable; long eectuning.org history |
| **SAD806x** | C# WinForms GUI | Interactive RE, compare, export XDF/XLS/SQLite | GPL-3.0 | OpenEEC; rich UI forms |
| **Ghidra-EEC-806x** | Ghidra SLEIGH processor | Interactive graph/decompile | Apache-2.0 | Small module; community experimental |
| **Bill Lawrence (BL) disassembler** | Older CLI (dirfile) | Historical RE | Unclear packaging | Forum references 2015+ |
| **Commercial RE (TunerCat et al.)** | Closed | Product history | Proprietary | Claims early 8061 RE |

No public **cycle-accurate** full EEC emulator was found that replaces these tools for ISA RE (see open questions).

---

## 2. SAD — tvrfan/EEC-IV-disassembler

### 2.1 Identity

- **URL:** https://github.com/tvrfan/EEC-IV-disassembler  
- **FACT (README):** Semi Automatic Disassembler for Ford EEC-IV and V binaries.  
- **Latest stable cited:** 4.13  
- **Layouts:** `Win32/` (SADvvv.exe), `Linux64/`, `source/`, `Docs/`, `Development/`  
- **GUI wrapper:** SADWIN.exe (creates `sad.ini` on first run)

### 2.2 Design philosophy

**FACT (README):**

- Intended to understand **how EEC code works**, not as a tuning/commercial tool.
- User commands in `_dir` files are treated as **master** and can **break** processing if wrong.
- Recovery advice: run **without** directive file, or use `_dir` with only `SYMBOL` commands, to isolate user error vs SAD bugs.

**INFERENCE (from eectuning discussions):** SAD builds a static control-flow tree via jumps/calls/returns and applies extra checks for banked code—suited to Ford’s table-driven strategies.

### 2.3 Documentation artifacts (in repo)

| File | Content |
|------|---------|
| `SAD_user_manual.pdf` | User manual |
| `SAD_commands_definition.pdf` | Directive / comments command language |
| `SADWIN.pdf` | Windows wrapper |
| `Versions.txt` / `Version.txt` | Changelog |

### 2.4 Build / run notes

- Source: straight compile/link of `.cpp`/`.h` (CodeBlocks/Codelite mentioned; no polished makefile historically).
- `sad.ini` path config; `SAD -c 'path'` if ini not adjacent.
- Linux: chmod executables after clone.

### 2.5 Emulator workflow with SAD

1. Disassemble stock bin **without** heavy directives → baseline listing.  
2. Identify reset/interrupt vectors, init, scheduler, HSO fuel/spark paths.  
3. Add SYMBOL directives for known cal pointers from GUFB book / BE def.  
4. Diff against modified bins to find cal vs code boundaries.  
5. Feed symbol names into Ghidra or test harnesses.

**Emulator relevance:** SAD listings are the practical ground truth for **control flow** and **immediate operand patterns**; not for cycle counts.

---

## 3. SAD806x — OpenEEC-Project

### 3.1 Identity

- **URL:** https://github.com/OpenEEC-Project/SAD806x  
- **Language:** C# (large WinForms surface)  
- **License:** GPL-3.0 (LICENSE in tree)

### 3.2 Observable capabilities (from source names)

| Area | Classes / forms |
|------|-----------------|
| Binary / banks | `SADBin.cs`, `SADBank.cs` |
| Opcodes | `SADOPCode.cs` |
| Fixed structures | `SADFixedRegisters`, `Scalars`, `Tables`, `Functions`, `Sigs`, `Structures` |
| Calibration view | `SADCalib.cs`, `ElemDataForm` |
| Export | `SADXdf.cs`, `SADXls.cs` |
| Persistence | `SQLite806x*.cs`, repository sync forms |
| Compare | `CompareForm`, `CompareGraphForm`, `CompareRoutinesForm` |
| Search | signatures, hex, bit flags |

**INFERENCE:** SAD806x aims to be an integrated **definition builder** (BE/TunerPro oriented) on top of 806x understanding—not only a text listing tool.

### 3.3 Relation to SAD

**UNKNOWN:** Exact reuse of tvrfan engine vs reimplementation. Treat as sibling ecosystem; validate outputs against SAD 4.13 on shared bins.

---

## 4. Ghidra-EEC-806x

### 4.1 Identity

- Upstream: https://github.com/mercury64/Ghidra-EEC-806x  
- OpenEEC fork: https://github.com/OpenEEC-Project/Ghidra-EEC-806x  
- **License:** Apache-2.0  

### 4.2 Install (README)

1. Install JDK + Ghidra.  
2. Clone into `Ghidra/Processors/` renaming to `806x`.  
3. Compile SLEIGH:  
   `./support/sleigh -u -n -a Ghidra/Processors/806x/`  
4. Import binary; select 806x language; set load options.

### 4.3 Acknowledgements (README)

- EFI Dyno Tuning  
- SAD (tvrfan)  
- Ghidra project  

### 4.4 Emulator relevance

Ghidra provides:

- Cross-refs and call graphs for large multi-bank images  
- Possible P-Code for symbolic experiments  

**Risks / UNKNOWN:** Completeness of 8061-specific ops vs 8096; bank switching semantics; accuracy of decompiler for register-window / PSW quirks.

**Recommended:** Use Ghidra **with** SAD listings, not instead of them, until validated.

---

## 5. Bill Lawrence disassembler

**FACT (eectuning.org threads ~2015):** Community members used BL disassembler with `dirfile.txt` style directives; some preferred it for certain constructs (e.g. short indexed DIVU discussions).

**UNKNOWN:** Current canonical download; license; maintenance.

**Next:** Forum attachments / Google Drive links referenced in historical threads—verify before depending on them.

---

## 6. Supporting documents for disassembly

| Document | Why it matters |
|----------|----------------|
| Intel MCS-96 / 8096 user manuals | Baseline ISA, addressing modes |
| Cloud *Technical Notes* (eectch98) | 8096 vs 8061/5 instruction differences, vectors, register map (when full text available) |
| `8061_opcodes` / `8061_opcodes.txt` in Useful-Docs / corpus | Community opcode tables |
| Ford strategy books (GUFB etc.) | Name routines and cal symbols |
| EEC-IV Software Manual / Custom IC Architecture (OpenEEC) | Hardware memory map constraints |

**FACT (Cloud intro):** Reader encouraged to study 8096 literature; 8061 is a close cousin with differences.

---

## 7. Suggested RE pipeline (this project)

```
ROM dump (.bin)
    │
    ├─► SAD cold disasm ──► listing_v0
    │         │
    │         ├─► + GUFB book PIDs / BE free def addresses
    │         └─► listing_v1 (symbols)
    │
    ├─► Ghidra 806x import (optional) ──► graphs, notes
    │
    ├─► SAD806x (optional) ──► draft XDF/XLS for cal region
    │
    └─► Emulator harness
              ├─ unit: opcode conformance vs MCS-96/8061 notes
              ├─ integration: boot to idle loop / self-test stub
              └─ cal tests: table walk with known A9L values
```

---

## 8. Community RE venues

| Venue | Content |
|-------|---------|
| eectuning.org **EECGeeks** (`viewforum.php?f=8`) | BIN hacking, defs, SAD progress |
| eectuning “first steps – Disassembly walkthrough” | Points to SAD GitHub |
| pcmhacking.net Ford / hardware notes | Silicon, ROM types, unused code, CART |
| StackExchange (retro / RE) | Pointers only; low new technical depth |

---

## 9. What disassemblers do **not** give you

- Cycle-accurate timing and wait states  
- Analog front-end and sensor electrical behavior  
- Full peripheral chip (DUCE/DARC/etc.) models  
- Guaranteed correct analysis of **self-modifying** or **checksum-protected** regions without directives  
- Legal rights to redistribute OEM code

For I/O side effects and timing, see [`../05-hardware-io/`](../05-hardware-io/) and [`../08-emulator-notes/`](../08-emulator-notes/).
