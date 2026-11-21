# ROM Load Formats and Dump Structure

How genuine EEC dumps are stored and how an emulator should map them into the 8061/8065 address space.

---

## 1. What a “dump” contains

### FACT / community practice

- Production modules store **strategy** (algorithms/code) and **calibration** (scalars, tables, function data) in external M-Bus memory devices, not in large on-CPU mask ROM (S1, S11).
- Aftermarket and RE dumps are almost always **raw binary images** of that external memory (`.bin`), obtained via:
  - J3 service port readers (EEC Tuner, Moates QuarterHorse, etc.),
  - Direct chip read (risky — nonstandard packages),
  - Dealer/Ford flash tools (later flash modules / EEC-V).

### Terminology

| Term | Meaning |
|------|---------|
| Strategy | Control algorithms / code (relatively stable across calibrations in a family) |
| Calibration | Scalars, tables, transfer functions (vehicle-specific) |
| Binary / bin / tune | Concatenated image used by tools; may include both |
| KAM | Keep-alive RAM — **not** part of ROM dump; runtime adaptive + DTCs |
| Checksum | Strategy integrity; ranges strategy-dependent (community RE) |

---

## 2. CPU address placement (8061)

### FACT (S1, S9)

- Reset vector / entry: **`PC = 0x2000`**.
- Interrupt vectors: **`0x2010`–`0x201F`**.
- Program memory fills upward from `0x2000` through tens of KB.

### INFERENCE — load rules for emulator

```
if bin_size <= 0xE000:
    # Common: image is "from 0x2000" only
    load(bin, cpu_base=0x2000)
else if bin_size == 0x10000:
    # Full 64K image including low memory placeholders
    load(bin, cpu_base=0x0000)
else:
    # Heuristic: search for vector table signature at offset 0x10 within a 0x2000-aligned region
    detect_and_load()
```

**Validation after load:**

1. `mem16[0x2010]`…`mem16[0x201E]` are even addresses within ROM range (typical).  
2. First instructions at `0x2000` disassemble cleanly in SAD/Ghidra-806x.  
3. Checksum routine (if known for strategy) matches published values.

---

## 3. Typical image sizes

| Size | Interpretation | Notes |
|------|----------------|-------|
| 8–16 KB | Early modules | Single small ROM device |
| 32 KB (`0x8000`) | Very common EEC-IV | Often maps `0x2000`–`0x9FFF` |
| 56 KB | Some full dumps | Tool-dependent |
| 64 KB (`0x10000`) | Full address space image | May zero-fill unused low memory |
| 128–256+ KB | Multi-bank 8065 | Concatenated banks |

**UNKNOWN:** Single canonical multi-bank file layout across all tools. Moates/BE, Tweecer, and DIY dumpers may differ (bank order, gaps, headers).  
**FACT (2026-11-20, the 39 public EEC-V images):** 112 KB = banks 1 and 8 in file order [1, 8] or [8, 1]; 256 KB = banks [0, 1, 8, 9]. The emulator finds the order from the content (code checksum) ([`../09-calibrations/rom-format.md`](../09-calibrations/rom-format.md) §7; `../../emulator/docs/plans/eec-v.md` M4).

---

## 4. Headers and metadata

### FACT / practice

- Many community bins are **headerless**.
- Some tool formats add small headers or sidecar files (`.xdf`, definition spreadsheets, SAD `_dir` directives) — **not** part of CPU memory.
- Emulator should accept:
  - raw `.bin`
  - optional JSON/YAML **load map** (base address, banks, entry override)

**Do not invent** a proprietary header requirement for v1.

---

## 5. 8065 multi-bank layout

### FACT

- 8065 adds memory controller for up to ~1 MB (S9, S11).
- Opcodes: `ROMBANK`, `BANK0`–`BANK3` (S1).
- Community: up to 4 ROM/tuner banks + register banks (S16 search snippets).
- EEC-V dump tools claim full multi-bank dumps (e.g. ~224 KB four-bank mentions in community).

### INFERENCE — emulator representation

```
struct BankedMemory {
    u8 *rom_banks[N];   // each often 64KB logical window
    u8 data_bank;       // BANK0..3 for register/data view
    u8 code_bank;       // ROMBANK effect on fetches
};
```

Exact window size per bank and which CPU addresses are banked vs fixed **UNKNOWN** without S3/S4.  
**Status 2026-11-21:** from S3/S4: Table 6-6 and the bank rules are transcribed in `../02-processors/8065/tables.md` §5a-5c, and implemented in the emulator's 8065 core (`../../emulator/docs/plans/eec-v.md` C4, M4).

### Recommended load map file (proposal, not a standard)

```yaml
# example only — not an industry standard
cpu: 8065
xtal_hz: 24000000
reset_pc: 0x2000
reset_code_bank: 0
banks:
  - id: 0
    file: bank0.bin
    load_at: 0x2000
  - id: 1
    file: bank1.bin
    load_at: 0x2000
regions:
  kam: { base: 0x0A00, size: 0x200, file: kam.bin optional }
  ext_ram: { base: 0x0100, size: 0x300 }
```

---

## 6. KAM and non-ROM state

| Region | In ROM dump? | Emulator init |
|--------|--------------|---------------|
| Strategy/cal ROM | Yes | Load from bin |
| Register file | No | Zero or reset defaults |
| SFRs | No | Hardware reset values (**UNKNOWN** exact) |
| External RAM | No | Zero |
| KAM | No (unless special dump) | Zero or load snapshot for adaptive state |
| Console windows | No | Open bus / ignore |

**KAM** holds learned adaptations and continuous DTCs (S1). For deterministic tests, start KAM cleared; for “resume car” tests, load a captured KAM image if available.

---

## 7. Strategy vs calibration split inside the image

### FACT (conceptual)

Ford separates strategy and calibration development (S5, community). In the binary they are typically **linked into one address map**, not two files.

### Emulator relevance

- Emulator does **not** need to know strategy vs cal boundaries to execute.
- Boundaries matter for:
  - checksum ranges,
  - tuning tools,
  - documentation (`../09-calibrations/`).

SAD and definition files help locate tables; emulator only needs correct bytes at addresses.

---

## 8. Checksums and anti-tamper

### Practice

- ROMs include checksums verified at startup or self-test.
- Wrong checksum may set codes or enter LOS (limited operation strategy) — strategy-dependent.

### Emulator

- Implement enough of boot that checksum code runs.
- Provide **hook to patch checksum** or **skip** for experimental images.
- Do **not** assume one universal algorithm across years.

---

## 9. Tooling for load validation

| Tool | Use |
|------|-----|
| SAD (S13) | Disassemble; confirm entry and vectors |
| Ghidra-EEC-806x (S15) | Cross-check decode |
| Binary Editor / Moates defs | Known cal layouts (A9L, etc.) |
| Custom `bininfo` | Report size, vector words, entropy |

---

## 10. Emulator load checklist

1. Identify CPU class (8061 vs 8065) from vehicle/module or bin heuristics.  
2. Choose load base (`0x2000` vs full 64K).  
3. Map banks if 8065.  
4. Init RAM/KAM/SFR.  
5. Set `PC=0x2000`, clear or set bank IDs.  
6. Enable watchdog policy (on/off).  
7. Attach host I/O script (PIP, ADC).  
8. Run until first breakpoint / N states / self-test complete.

---

## 11. Unknowns specific to dumps

- Bank concatenation order for multi-bank DIY dumps.  
- Whether some tools store banks at `0x0000` or `0x2000` relative offsets.  
- Flash sector layout for rewritable EEC-V (programming code in extra bank — community notes). A static scan of the 39 public EEC-V images found no flash erase/program routine in the strategy images (INFERENCE, static; [`../06-diagnostics/scp-flash/tools/`](../06-diagnostics/scp-flash/tools/README.md), [`../06-diagnostics/scp-flash-and-debug.md`](../06-diagnostics/scp-flash-and-debug.md)).  
- Exact A9L file size variants in the wild.

Track resolved layouts under `../09-calibrations/<id>/`.
