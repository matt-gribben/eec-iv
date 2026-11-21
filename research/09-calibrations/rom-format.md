# EEC-IV / EEC-V ROM Dump Formats

**Audience:** emulator loader + dump curators under `roms/`  
**Access date:** 2026-08-03  
**Cross-links:**  
[`../08-emulator-notes/rom-load-and-bin-format.md`](../08-emulator-notes/rom-load-and-bin-format.md) ·  
[`../04-memory-map/technical-notes.md`](../04-memory-map/technical-notes.md) ·  
[`../07-tools-and-community/definition-formats.md`](../07-tools-and-community/definition-formats.md) ·  
[`../03-instruction-set/`](../03-instruction-set/)

Legend: **FACT** | **INFERENCE** | **UNKNOWN**

---

## 1. What “the ROM” is

### FACT

- Production EEC-IV modules store **strategy (code)** + **calibration (data)** in external M-Bus memory, not a large on-CPU program ROM.
- Community “bin” files are almost always **raw octets** of that external memory (and sometimes tool padding), **not** a full PCB netlist dump.
- **KAM** (adaptive + continuous DTCs) is **battery-backed RAM** — normally **absent** from a ROM dump.

### Terminology

| Term | Meaning |
|------|---------|
| Catch code | 3–4 char sticker ID (1GAA, BABY, A9L) identifying the **calibration image** family |
| Strategy | Ford name for the **executable + structure** (e.g. GUFB, GTAS4, CBAZA) |
| Calibration | Scalars, functions, tables for a vehicle fitment |
| Hardware code | Module electronics family (EMA-100, SFI-MA12A, SMD-333, …) |
| Bank | 8065 multi-bank window; classic 8061 is single 64 KiB space |

For **1GAA / 1GAB / BABY**: catch codes on **EMA-100** hardware; strategy class **GTAS4** (named for 1GAA). See per-cal notes.

---

## 2. Formats used by tools

| Format | Producer / user | Contents | Emulator action |
|--------|-----------------|----------|-----------------|
| **Raw `.bin`** | TwEECer save, Moates box read, DIY | Headerless strategy+cal image | **Primary load format** |
| **BE / Moates working bin** | Binary Editor | Usually raw; size must match strategy `PCMType` | Same as raw if no wrapper |
| **TwEECer `.ccf`** | CalEdit/CalCon | Proprietary cal package / patches | **Do not** load as ROM; convert via tool to `.bin` |
| **TunerPro project** | XDF + bin | Definition is sidecar; bin is still raw | Load bin only |
| **SAD project** | `.bin` + `_dir` / listing | Dir is analysis metadata | Load bin only |
| **Moates multi-bank concat** | QH 2/4-bank dumps | Multiple 64 KiB logical banks concatenated | Need bank map ([`../08-emulator-notes/rom-load-and-bin-format.md`](../08-emulator-notes/rom-load-and-bin-format.md)) |
| **Chip / EPROM file** | Device programmer | May be exact ROM device image (same as J3 if single device) | Treat as raw; check size |
| **Encrypted Destiny / commercial** | Destiny F8 etc. | May be non-plaintext | **Out of scope** until decrypted |

### FACT / practice

- Most community BOA / Mustang dumps are **headerless raw**.
- Tool-specific sidecars (`.xdf`, BE `.xls`/`.cry`, SAD dirs) are **not** mapped into CPU memory.

---

## 3. CPU address placement (8061 EEC-IV)

### FACT

- Reset: **`PC = 0x2000`**
- Interrupt vectors: **`0x2010`–`0x201F`**
- Program memory extends upward from `0x2000`

### Loader heuristics (INFERENCE — community + prior corpus)

```
if size <= 0xE000:
    # image is payload from 0x2000 (common J3 extract)
    load(bin, base=0x2000)
elif size == 0x10000:
    # full 64K image including low memory placeholders
    load(bin, base=0x0000)
elif size in (0x8000, 0xE000, 0xC000, ...):
    # tool-specific; try base 0x2000 first, verify vectors
    load(bin, base=0x2000)
else:
    # multi-bank or unknown — require explicit map
    reject_or_map_file()
```

**Post-load checks:**

1. Words at `0x2010`…`0x201E` look like even code addresses in ROM range.
2. Bytes at `0x2000` disassemble cleanly (SAD / Ghidra-806x).
3. Optional: strategy checksum routine passes (when algorithm known).

---

## 4. Typical image sizes

| Size | Interpretation | Notes |
|------|----------------|-------|
| 8–16 KiB | Early modules | Less common for 91–93 Cosworth |
| **32 KiB** (`0x8000`) | Common EEC-IV | Often maps `0x2000`–`0x9FFF` |
| **56 KiB** | Some tool dumps | BE `EEC_56K` class strategies |
| **64 KiB** (`0x10000`) | Full space image | May zero-fill unused low memory |
| 128–256+ KiB | Multi-bank **8065** | Concatenated banks; not expected for classic EMA-100 BOA |

**UNKNOWN for 1GAA/1GAB/BABY:** exact production ROM size and typical TwEECer dump length — **do not invent**. Measure when dumps arrive.

---

## 5. Strategy vs calibration split

### FACT (conceptual)

- Ford develops **strategy** and **calibration** separately; in the field they are **one linked binary**.
- Tuning tools expose **only data** (via defs); code remains opaque unless reverse-engineered.

### INFERENCE for BOA family

- 1GAA / 1GAB / BABY likely share **most strategy code** with small **cal region** deltas (AA/AB/AC revisions).
- Binary comparison of three dumps is the right way to locate cal vs code — **pending acquisition**.

### Emulator

- Does **not** need strategy/cal boundary to execute.
- Needs boundary for: checksum ranges, def authoring, documentation.

---

## 6. Checksums

### Practice (community)

- Startup / self-test may verify ROM checksums; failure can force LOS or set codes — **strategy-dependent**.
- Binary Editor strategy Config sheets list `ChecksumStart*`, `ChecksumEnd*`, `ChecksumStore` (hint, not silicon law).

### For GTAS4 / 1GAA family

- **UNKNOWN** algorithm and address ranges (no public BE Config for GTAS4 in this corpus).
- **Do not invent** polynomial, seed, or sum ranges.

### Emulator recommendation

1. Run stock dump so checksum code can execute.
2. Provide hook to **skip** or **patch** checksum for experimental images.
3. Derive algorithm from disassembly once a dump exists ([`../03-instruction-set/`](../03-instruction-set/)).

---

## 7. Multi-bank (8065) notes

Relevant for EEC-V and late banked modules (**not** the default assumption for 1GAA/1GAB/BABY).

### FACT

- 8065: `ROMBANK`, `BANK0`–`BANK3`; up to ~1 MB class designs.
- Community dumps may concatenate banks; **order is tool-dependent** (**UNKNOWN** universal standard).
- The 39 public EEC-V images (2026-11-20): 112 KB = 2 × 56 KB, banks 1 and 8, file order [1, 8] (CDAN4/6, CCAQA) or [8, 1] (CQAB1, XDT2); 256 KB = 4 × 64 KB in order [0, 1, 8, 9]. FACT for 112 KB (only that order makes the code checksum sum to zero); the 256 KB order rests on four clues together ([`../../emulator/docs/plans/eec-v.md`](../../emulator/docs/plans/eec-v.md) M4, conflict K7).

### Loader

- Require explicit YAML/JSON bank map (see proposal in [`../08-emulator-notes/rom-load-and-bin-format.md`](../08-emulator-notes/rom-load-and-bin-format.md)).
- The emulator detects the image class and bank order from the content; an explicit bank map overrides detection (`emulator/src/image.rs`; eec-v.md M4).

---

## 8. What an emulator loader needs (checklist)

| Requirement | Detail |
|-------------|--------|
| File I/O | Raw binary path; optional size assert |
| CPU class | 8061 vs 8065 (user flag or heuristic) |
| Load base | `0x2000` or `0x0000` or bank map |
| Vector smoke test | `0x2010`–`0x201F` |
| RAM init | Register file, external RAM, **KAM clear or snapshot** |
| SFR reset | Hardware defaults (**UNKNOWN** exacts — see memory map notes) |
| Entry | `PC=0x2000`, bank IDs if 8065 |
| Sidecar ignore | `.xdf`, `.xls`, `.ccf`, SAD dirs |
| Integrity | Optional sha256 vs [`roms/MANIFEST.md`](./roms/MANIFEST.md) |
| Debug | Trace first N instructions; compare to SAD listing |

---

## 9. Curating files under `roms/`

Naming convention (**proposal**):

```
<catch>_<part-optional>_<tool-optional>_<bytes>.bin
e.g. 1GAA_91GB-12A650-AA_tweecer_32768.bin
```

Required MANIFEST columns: id, filename, sha256, size_bytes, source URL, notes.

**Legal / provenance:** only store dumps that are **lawfully obtained** (owner hardware read or clearly public-domain/shared community archive). Record source URL. Prefer community archives over paywalled “bin shops.”

---

## 10. Tool dump recipes (community practice)

| Tool | Dump path |
|------|-----------|
| **TwEECer RT** | Connect J3, power EEC, “upload/save bin” in CalCon/CalEdit — produces catch-named or generic `.bin` |
| **Moates QH** | BE or Moates software “read stock”; fw ≥1.6 for some read features |
| **Moates F2E + Burn2** | Box read without RT |
| **Chip clip** | Last resort; package may be nonstandard |

For **1GAA**: owners have confirmed TwEECer can save a bin even when **no def** exists to edit it (eectuning t=17477).

---

## 11. Open format questions (target cals)

1. Exact dump size from TwEECer vs QH for EMA-100 BOA.
2. Whether image starts at file offset 0 = CPU `0x2000` content.
3. Checksum algorithm for GTAS4.
4. Any 8065 banking on late European V6 (expect **no** for 91–93 BOA EEC-IV).

When resolved, update this file and the per-cal `technical-notes.md`.
