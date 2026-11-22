# Strategy vs Calibration (System Overview)

**Topic ID:** `eec-iv-architecture` / strategy-vs-calibration  
**Last updated:** 2026-08-03  
**Legend:** **FACT** | **INFERENCE** | **UNKNOWN**

Deep structure notes (bank layouts, ID bytes, tool ID methods, emulator loaders, 1GAA/1GAB/BABY):  
→ **[`../09-calibrations/strategy-structure.md`](../09-calibrations/strategy-structure.md)**

---

## 1. Core distinction

### FACT (Binary Editor Help §1.3; Getting Started §1.3)

Ford EEC software has **two conceptual parts** that live together in the module program memory:

| Concept | Also called | What it is | Example |
|---------|-------------|------------|---------|
| **Strategy** | Definition | Algorithms + **memory map** (where parameters live and how control is calculated) | **GUFB**, **GTAS4** |
| **Calibration** | Catch code, tare tag, binary, tune | **Data** the strategy consumes (scalars, functions, tables) | **A9L**, **1GAA**, **BABY** |

Official BE wording: the calibration is “the raw data that gives the strategy its inputs for calculations” (idle setpoints, spark tables, …).

### FACT (system consequence)

- The vehicle runs **one binary image** (strategy code + calibration data linked).  
- Tuners and tools *edit data* through a strategy **definition file**; they do not recompile Ford strategy source.  
- Changing algorithms requires reverse engineering / patching **code**, not only cal tables.

### FACT (community restatement)

“The strategy is the program running everything, whilst the catch code is just the database (or tune) the strategy uses.” (TCCoA EEC Tuning; consistent with BE.)

---

## 2. How calibration data is organized

### FACT (Cloud *Technical Notes*; Mike Wesley Calibrator lineage)

| Kind | Role | Typical form |
|------|------|--------------|
| **Scalar** | Single value: limits, injector size, idle RPM, switches, CID, … | 1/2/4-byte constant |
| **Function** | 1-D curve (transfer function) | X/Y points (MAF V→kg/h, spark vs RPM, …) |
| **Table** | 2-D map | Z matrix vs axes (RPM×load spark/fuel, …) |

**FACT:** Tables use **4-point interpolation**.  
**FACT:** Scaling is usually **binary-point** fixed-point (÷4, ÷8, ÷512, …), not IEEE float on classic EEC-IV.

### FACT (Binary Editor strategy worksheets)

Definitions expose Scalars / Functions / Tables / Payload / Config sheets. Config includes checksum address ranges, `PCMType` (`EEC_32K` … `EEC_256K`), and related tool metadata. Equations in defs are for **display and human editing**, not executed by the MCU.

Detail: [`../07-tools-and-community/definition-formats.md`](../07-tools-and-community/definition-formats.md).

---

## 3. How strategy and calibration relate in the image

### FACT

- Strategy and calibration are **developed as separate concerns** but **ship as one ROM/EPROM/OTP image**.  
- On 8061-class modules, program space typically starts at **`PC = 0x2000`** with interrupt vectors at **`0x2010`–`0x201F`**.  
- Calibration **segment pointers** often sit in the first tens of bytes after reset (Cloud: ~30–50 bytes after `0x2000`; A9L-class example uses a count at `0x2020` and a **linked list** of cal segment bases).

### INFERENCE

- Same-strategy catch codes (e.g. A9L vs A9P) share most code and differ mainly in data.  
- Strategy revisions can move both code and cal addresses (e.g. GUF1 vs GUFB community notes).  
- European Cosworth **1GAA / 1GAB / BABY** likely share one strategy family (**GTAS4** named for 1GAA) with letter-suffix cal revisions — **unproven without dumps**.

### Emulator note

Execution needs correct **bytes at addresses**. Knowing strategy vs cal **boundaries** is optional for run, required for checksum documentation, def authoring, and RE.

---

## 4. Catch code vs strategy name vs hardware

| Label | Identifies | Example |
|-------|------------|---------|
| Catch code (sticker) | Specific calibration / service ID | A9L, T4M0, **1GAA**, **BABY** |
| Strategy name | Algorithm + map structure family | GUFB, CBAZA, **GTAS4** |
| 12A650 part + suffix | OEM engineering revision | 91GB-12A650-AA |
| Hardware / module code | Electronics family | EMA-100, SFI-MA… |

**FACT (BE):** Catch code is a **3–4 character** phrase on the 60- or 108-pin connector sticker. User must know catch code **and** its strategy before opening a tune in Binary Editor.

**FACT:** Public US catch-code lists map many applications (A9L = 89–93 Mustang 5.0 MAF manual, etc.). Priority European Cosworth codes are documented in this corpus under [`../09-calibrations/`](../09-calibrations/).

---

## 5. Bank layouts (tool-facing)

### FACT (Binary Editor Help §4.5.2)

| Approx. file size | Banks |
|-------------------|-------|
| 56 KiB | 1 |
| 112 KiB | 2 |
| 256 KiB | 4 |

Each bank ≈ **56 KiB** in BE’s model. **VID** (VIN, axle ratio, PATS) appears on **2- and 4-bank** tunes. In the public EEC-V images the VID PATS byte (FF13) is 00, and no PATS logic reads it. PATS is switched elsewhere ([`06-diagnostics/pats.md`](../06-diagnostics/pats.md)).

### FACT / INFERENCE

- Single-bank **8061** EEC-IV dumps are often 32–56–64 KiB class.  
- Multi-bank **8065** / EEC-V-class images need explicit bank maps for emulators.  
- Priority BOA Cosworth (1GAA/1GAB/BABY): **INFERENCE** single-bank; **size UNKNOWN**.

---

## 6. How tools “attach” a calibration to a strategy

| Tool | Method |
|------|--------|
| **Binary Editor** | Operator opens **strategy** `.xls`/`.cry`, then **calibration** `.bin`. Size → bank count. Optional paid **database** maps catch→strategy→bin. Does not magically ID unknown strategies from content alone in the classic path. |
| **TwEECer CalEdit** | Select strategy matching PCM; edit/save bin or `.ccf`. Can dump bins without a full def. |
| **TunerPro** | XDF definition + bin; community-supplied quality. |
| **Moates EEC Editor** | Per-strategy DEF purchase. |
| **Community lookup** | Catch-code → strategy tables (historical TwEECer ccode pages, eectuning threads, Moates support lists). |
| **RE (SAD/Ghidra)** | Discover structure from code; then author defs. |

**FACT:** Wrong definition mislabels parameters; wrong image on wrong hardware fails operationally (checksum, sensors, strategy features).

---

## 7. Signature / ID content in dumps

| Signal | Status |
|--------|--------|
| `0x2000` entry + `0x2010` vectors | **FACT** family standard |
| Cal pointer list near `0x2020` | **FACT** for documented A9L-class; **UNKNOWN** for GTAS\* |
| Checksum windows / `ROM_TO` store | **FACT** as concept (BE Config / GUFB notes); algorithm **strategy-dependent** |
| ASCII catch/strategy strings | **UNKNOWN** universal; search when dump exists |
| Sticker catch code | **FACT** service authority regardless of in-ROM text |

---

## 8. Priority corpus examples

| Catch | Strategy | Notes |
|-------|----------|-------|
| A9L (and kin) | GUFB | Best public address maps; structure reference only |
| **1GAA** | **GTAS4** (**FACT**, sailorbob) | BOA Cosworth; public dump **not** in repo |
| **1GAB** | **UNKNOWN** (family **INFERENCE**) | Same EMA-100 BOA letter revision |
| **BABY** | **UNKNOWN** (family **INFERENCE**) | Interchangeable hardware reports with 1GAA |

Full attach model, loader checklist, bank/VID detail:  
[`../09-calibrations/strategy-structure.md`](../09-calibrations/strategy-structure.md).

---

## 9. Emulator implications (short)

1. Load **full raw image**; ignore definition sidecars for memory map.  
2. Implement 8061/8065 execution + peripherals; do **not** interpret “strategy” as a separate VM.  
3. Optional: use defs only for test harnesses (table lookup helpers).  
4. Provide checksum skip/patch for experimental images.  
5. Track catch/strategy as **metadata**, not as load-time silicon fields unless disassembly proves otherwise.

See [`../08-emulator-notes/rom-load-and-bin-format.md`](../08-emulator-notes/rom-load-and-bin-format.md).

---

## 10. Sources (overview)

| Source | Reliability | Content |
|--------|-------------|---------|
| Binary Editor Help / Getting Started (local PDFs under `../10-sources/pdfs/`) | **B−** | Definitions, banks, VID, workflow |
| Tom Cloud EEC-IV Technical Notes (1997/98 local PDFs) | **B** RE compilation | Scalars/functions/tables, A9L pointers |
| GUFB strategy book text | **B** Ford doc extract | Strategy/cal language, ROM_TO notes |
| eectuning (GTAS4/1GAA threads) | **B–C** | European Cosworth strategy naming |
| Catch-code catalogs (grandmarq, ludicrous-speed) | **C** secondary | US catch applications |
| Corpus `09-calibrations/*` | Synthesis | BOA targets, dump status |

Access date for web checks: 2026-08-03.

---

## 11. Open questions

- Exact cal-pointer and checksum layout for **GTAS4** / BOA dumps.  
- Strategy identity of **1GAB** and **BABY**.  
- Whether BE (or any tool) can fingerprint strategy from raw content without a sticker (partial heuristics only — **UNKNOWN** reliability).  
- Canonical multi-bank concatenation order across all dump tools.

Track resolution in [`../09-calibrations/strategy-structure.md`](../09-calibrations/strategy-structure.md) and per-cal notes.
