# Strategy Structure and How Calibrations Attach

**Audience:** RE, definition authors, emulator loaders  
**Access date (web / local PDFs):** 2026-08-03  
**Legend:** **FACT** | **INFERENCE** | **UNKNOWN** | **CONFLICT**

**Cross-links:**  
[`./rom-format.md`](./rom-format.md) ·  
[`./comparison.md`](./comparison.md) ·  
[`./1GAA/`](./1GAA/) · [`./1GAB/`](./1GAB/) · [`./BABY/`](./BABY/) ·  
[`../01-eec-iv-system/strategy-vs-calibration.md`](../01-eec-iv-system/strategy-vs-calibration.md) ·  
[`../07-tools-and-community/definition-formats.md`](../07-tools-and-community/definition-formats.md) ·  
[`../04-memory-map/a9l-calibration-addresses.md`](../04-memory-map/a9l-calibration-addresses.md) ·  
[`../08-emulator-notes/rom-load-and-bin-format.md`](../08-emulator-notes/rom-load-and-bin-format.md)

---

## 1. Two layers, one binary

### FACT (Binary Editor Help §1.3; Getting Started §1.3)

Ford EEC software is conceptualized as **two co-resident layers** in the module’s external program memory:

| Layer | Community / Ford name | Role | Example ID |
|-------|----------------------|------|------------|
| **Strategy** | Strategy, definition, algorithms | Control code + fixed memory map: *where* parameters live and *how* they are used | **GUFB**, **GTAS4**, **CBAZA** |
| **Calibration** | Catch code, tare tag, binary, tune | Scalar / function / table **data** that feeds the strategy | **A9L**, **1GAA**, **BABY** |

Binary Editor wording (paraphrase of official help):

- Strategy = memory map + calculation algorithms.  
- Calibration = raw data inputs (idle setpoints, spark tables, …).

### FACT (field / community)

- Strategy is **stable across many catch codes** in a family (many Mustang MAF manuals share **GUFB**).  
- Catch codes identify a **specific vehicle fitment image** (engine, trans, market, emissions package).  
- In the **field image**, strategy code and cal data are **one linked binary**, not two separate files the ECU loads. Tuning tools *present* them separately via definition files.

### FACT (tccoa / community restatement)

Community summary: “The strategy is the program running everything, whilst the catch code is just the database (or tune) the strategy uses.” (TCCoA EEC Tuning discussion; matches BE definition.)

### What “attach” means

**INFERENCE (tooling model):** A calibration “attaches” to a strategy when:

1. Its **layout of scalars / functions / tables** matches the strategy’s code expectations (addresses, widths, packing).  
2. Community tools pair the catch code with a **definition file** for that strategy (BE `.xls` / `.cry`, TunerPro XDF, TwEECer strategy pick, Moates DEF).  
3. Optionally, internal identifiers (ROM checksum store, cal pointers, ASCII labels) match known patterns for that strategy.

**There is no separate “loader attach” step on the MCU** — the ROM image is already linked. “Attach” is a **human / tool / RE** concept.

---

## 2. Strategy code vs scalar / function / table data

### 2.1 Ford / Cloud taxonomy (FACT)

Tom Cloud *Technical Notes* (from Mike Wesley Calibrator demo + community RE) groups cal data as:

| Kind | Meaning | Storage shape (typical) |
|------|---------|-------------------------|
| **Scalar** | Single constant: switch, limit, injector size, idle RPM, CID, … | 1 / 2 / 4 bytes at a fixed address |
| **Function** | 1-D transfer curve (X→Y): MAF transfer, WOT spark vs RPM, injector offset vs VBAT, … | Interleaved or paired X/Y points |
| **Table** | 2-D map (Z vs row × col axes): base spark RPM×load, base fuel, accel enrich, … | Matrix of 1- or 2-byte cells; axes often from separate functions (“normalizers”) |

**FACT (Cloud):** EEC uses **4-point (bilinear-style) interpolation** on tables.  
**FACT (Cloud / GUFB strategy book):** Ford scaling commonly uses **binary-point** fixed-point (e.g. divide by 4, 8, 512) rather than IEEE float in classic EEC-IV.

### 2.2 Strategy book naming (FACT — GUFB family)

Ford strategy books name parameters with PID-style identifiers:

- Scalars: descriptive constants / flags  
- Functions: often **`FN###`** (e.g. Cosworth TwEECer discussion of 1GAA: FN131, FN070, FN071, …)  
- Tables: multi-dimensional maps with axis links  

Binary Editor strategy worksheets map:

| BE sheet | Content |
|----------|---------|
| Scalars | Address, bytes, signed, equation (`X/512`, bit `B0`…), min/max, enums, levels |
| Functions | X/Y equations, length, units, payload tags for live trace |
| Tables | Address, rows/cols, Z equation, `YlabelLink` / `XlabelLink` KEYs to axis functions, Config bitfield (column-major, invert row headers) |
| Payload / TwEECer / QHorse | Live-log tags + optional patch bytes |
| Config | Checksum windows, `PCMType`, bank addressing, KAMRF bases, license flags |

**FACT (BE Help §7):** Equations and units are for **human display / edit scaling**. The MCU never reads the Excel equation — it runs its own code paths over the raw bytes.

### 2.3 Code region vs data region (conceptual)

```
CPU address space (classic 8061 single-bank sketch)
┌────────────────────────────────────────────────────────────┐
│ 0x0000–0x00FF  Register file / SFRs                        │
│ 0x0100–…       External RAM (strategy-dependent)           │
│ 0x0A00…        KAM (adaptive / DTCs) — NOT in ROM dump     │
│ 0x2000         Reset entry (code)                          │
│ 0x2010–0x201F  Interrupt vectors (code pointers)           │
│ 0x2020+        Early metadata / cal segment pointers       │
│ …              Strategy executable + library code           │
│ high ROM       Linked list of cal segments (functions,     │
│                tables, scalars) — strategy-dependent        │
└────────────────────────────────────────────────────────────┘
```

**FACT (Cloud, A9L-class example):** Cal segment **pointers** appear ~30–50 bytes after `0x2000`. Example structure:

```
2020: count (e.g. 08)
2022+: word pointers → cal segment bases
       e.g. 8C00, 8E5A, 8FD6, 93A8, 9430, 97A8, 9A7E, 9E5A
```

Each segment begins with a **pointer to the next** (linked list), then packed functions/maps/scalars.

**UNKNOWN / strategy-dependent:** Exact pointer count, addresses, and packing for **GTAS4 / 1GAA / 1GAB / BABY**. Do **not** assume A9L addresses apply to Cosworth BOA images.

### 2.4 What changes between calibrations of one strategy

| Change type | Typical when | Effect on binary |
|-------------|--------------|------------------|
| Cal-only revision (AA→AB→AC part letters) | Same strategy, emissions/idle/trans tweak | Differ mostly in data segments; code mostly identical |
| Strategy revision (e.g. GUF1→GUFB) | Feature add / layout shift | Code **and** addresses of values can move |
| Different strategy family | Different engine architecture | Entire image layout different; defs non-interchangeable |

**INFERENCE for 1GAA / 1GAB / BABY:**  
Part family `91GB-12A650-AA/AB/AC` with hardware **EMA-100** suggests **cal revisions on one strategy family**. Community names **GTAS4** for 1GAA; GTAS4/GTAS6 mentioned as behavioral cousins. **Confirm only with dumps** (binary diff + string/signature search).

---

## 3. Catch codes, strategies, and the priority trio

### 3.1 Naming

| ID type | Format | Example | What it identifies |
|---------|--------|---------|-------------------|
| **Catch code** | 3–4 alphanumeric, often pronounceable | A9L, T4M0, **1GAA**, **BABY** | Specific calibration / service sticker ID |
| **Strategy name** | Letter group, often 4 chars | GUFB, CBAZA, **GTAS4** | Algorithm + map structure family |
| **12A650 engineering part** | Plant + basic + suffix | 91GB-12A650-AA | OEM part revision of the module image |
| **Hardware code** | Module electronics | EMA-100, SFI-MA12A | PCB / connector family (not the tune) |

**FACT (BE Help §4.1):** Catch code is on the **60-pin or 108-pin** connector sticker (3–4 alphanumeric, e.g. A9L, DDX3). User must know catch code **and** which strategy it belongs to before loading BE.

**FACT (service lists):** Catch codes catalog vehicle applications (engine, years, MAF/SD, manual/auto). Classic US lists (grandmarq / fordfuelinjection catch-code pages) cover A9L, DA1, T4M0, etc.; **European Cosworth codes (1GAA/1GAB/BABY) are largely absent** from US-centric lists.

### 3.2 Priority calibrations (this corpus)

| Catch | Part suffix | Hardware | Strategy (community) | Confidence |
|-------|-------------|----------|----------------------|------------|
| **1GAA** | 91GB-12A650-**AA** | EEC-IV **EMA-100** | **GTAS4** | **FACT** (sailorbob, eectuning t=17477) |
| **1GAB** | 91GB-12A650-**AB** | EMA-100 | Unknown exact; **INFERENCE** GTAS4/6 family | Pending dump |
| **BABY** | 91GB-12A650-**AC** | EMA-100 | Unknown exact; same BOA family | Pending dump |

**FACT:** All three are Scorpio/Granada Cosworth **BOA** 2.9 24V, 91–93 Europe.  
**FACT:** 1GAA and BABY reported **hardware-interchangeable** on correct loom (Retro Rides).  
**FACT:** US GUFB / A9L defs **do not** map these images.

See [`./comparison.md`](./comparison.md) and per-cal `technical-notes.md`.

### 3.3 Classic reference pair (for structure study)

| Strategy | Catch examples | Why useful |
|----------|----------------|------------|
| **GUFB** | A9L, A9P, A3M, X3Z, … | Best-documented public addresses (Cloud, GUFB XDF, BE free GUFB.xls) |

Use GUFB/A9L as **structure reference**, never as address map for GTAS\*.

---

## 4. Common bank layouts

### 4.1 Binary Editor / Moates sizing (FACT — BE Help §4.5.2)

| File size (approx) | Banks | Notes |
|--------------------|-------|-------|
| **~56 KiB** | **1 bank** | Classic single-bank EEC-IV class dumps in BE workflow |
| **~112 KiB** | **2 bank** | Multi-bank (typically 8065 / late EEC-V-class tools) |
| **~256 KiB** | **4 bank** | Full multi-bank images |

BE: “Each bank uses **56k** of memory. Binary Editor will automatically detect the size of your tune.”

**Config `PCMType` values (BE Help §7.8):**  
`EEC_32K`, `EEC_56K`, `EEC_88K`, `EEC_112K`, `EEC_216K`, `EEC_256K`, `Unknown`.

### 4.2 Hardware vs dump size (FACT + INFERENCE)

| Class | CPU | Dump expectation for this corpus |
|-------|-----|-----------------------------------|
| Classic fox-body / many EEC-IV | **8061** single 64 KiB space | Often **32 KiB** device or **56 KiB** BE-style image; load base `0x2000` or full 64 KiB |
| Banked late EEC-IV / EEC-V | **8065** + bank opcodes | Concatenated multi-bank bins; VID block on **2- and 4-bank** tunes |
| **1GAA / 1GAB / BABY** | **INFERENCE:** 8061 single-bank | Exact size **UNKNOWN** until dump |

### 4.3 VID block (FACT — BE Help §4.5.2)

On **2-bank and 4-bank** tunes, a **Vehicle Identification Block (VID)** holds:

- VIN  
- Axle ratio  
- PATS / ignition-key security data  

**INFERENCE for BOA EMA-100:** Expect **no VID/PATS** class structure of late multi-bank EEC-V; field reports say **no PATS** on 91–93 BOA 1GAA/BABY.

### 4.4 Moates QuarterHorse modes (FACT — BE Help §5.2)

| Mode | Role |
|------|------|
| 0 | QH disabled; factory tune active (limited monitoring) |
| 1 / 5 | 4× single-bank with physical switch |
| **2** | 4× single-bank, software select — **recommended for 1-bank** |
| **3** | 4× two-bank — **recommended for 2-bank** |
| **4** | One four-bank image — **recommended for 4-bank** |

Emulator loaders should not confuse QH **slot modes** with CPU bank opcodes; they are host-tool multiplexing of whole images.

---

## 5. Signature / ID bytes in dumps

### 5.1 What is known

| Item | Status | Notes |
|------|--------|-------|
| Reset at `0x2000` | **FACT** | 8061/8065 family |
| Vectors `0x2010`–`0x201F` | **FACT** | 8 interrupt vectors |
| Early prologue patterns (`FF` NOP / `FA` DI class) | **FACT** community observation (Cloud / technical notes) | Not unique enough alone |
| Cal pointer block near `0x2020` | **FACT** for A9L-class; **UNKNOWN** for GTAS4 | Cloud linked-list example |
| `ROM_TO` checksum store | **FACT** naming in GUFB strategy-book change notes and BE Config | Address strategy-dependent; GUFB history moved ROM_TO toward calid area near `0x200A` (**strategy-book change log**) |
| ASCII catch code in ROM | **INFERENCE** sometimes present | Not guaranteed; sticker remains authority for service ID |
| Strategy name ASCII in ROM | **UNKNOWN** universal | Some strategies embed strings; do not assume |
| Checksum algorithm | **Strategy-dependent** | BE Config gives **windows**, not the polynomial |

### 5.2 How RE finds IDs in practice

1. **Hardware sticker** (primary service identity).  
2. **Chip silkscreen / die marks** (owner photos of 1GAA reported `1GAA` among other lot strings — unit-specific **FACT**).  
3. **File name** of community dumps (often `A9L.bin`, `1GAA.bin` — convenience only).  
4. **Binary comparison** of two catch codes on same strategy → isolate cal deltas.  
5. **SAD / Ghidra** of boot for checksum + pointer walks.  
6. **String search** for catch / strategy mnemonics once a dump exists.  
7. **Lookup tables** (TwEECer ccode pages, BE database tokens, Moates strategy lists, eectuning “what strategy does my EEC follow?”).

### 5.3 For 1GAA / 1GAB / BABY specifically

| Question | Status |
|----------|--------|
| Does GTAS4 embed “GTAS4” as ASCII? | **UNKNOWN** — no public dump |
| Shared code hash between AA/AB/AC? | **UNKNOWN** — expect high overlap |
| Distinct cal region offset | **UNKNOWN** — measure with `bsdiff` / xxd when dumps exist |
| Checksum store address | **UNKNOWN** |

---

## 6. How Binary Editor and community tools identify calibration IDs

### 6.1 Binary Editor workflow (FACT — Help §4.1–4.3)

BE does **not** fully auto-discover an unknown strategy from a random bin in the classic workflow. User steps:

1. Read **catch code** from EEC sticker (60- or 108-pin).  
2. Resolve **strategy** for that catch (lookup: TwEECer `ccode` pages historically, eectuning, BE database, Moates lists).  
3. **Open strategy** file first: e.g. `DEF\GUFB\GUFB.xls` — parameters appear with **no values**.  
4. **Open calibration** `.bin` second: e.g. stock `A9L.BIN` under the strategy folder.  
5. BE maps addresses from the strategy onto the bin; checksum recompute on save per Config.

**Database mode (FACT):** A BE “database” groups strategies and associated calibrations; opening a DB entry opens strategy then cal. Token model for paid write locks is commercial tooling detail, not MCU behavior.

**Auto size detect (FACT):** From file length → 1 / 2 / 4 bank model (§4.5.2).

**Compare mode (FACT):** Up to four compare bins against a base; useful for 1GAA vs 1GAB vs BABY once dumps exist.

### 6.2 TwEECer / CalEdit

**FACT (community + prior corpus notes):**

- Strategy must be **selected to match** host PCM for meaningful editing.  
- Hardware can **save a full bin** even when **no def** exists (confirmed for 1GAA on eectuning).  
- Stock calibrations often distributed under catch-code names.  
- Proprietary `.ccf` packages ≠ raw ROM for emulator load.

### 6.3 TunerPro

**FACT:** XDF is a community definition of constants/tables for a binary; multi-OEM. Local sample: [`../10-sources/GUFB.xdf`](../10-sources/GUFB.xdf). ADX = realtime stream defs. Quality varies; authors disclaimer use-at-own-risk.

### 6.4 Moates EEC Editor

**FACT:** One DEF per strategy under install `definitions\`; paid per-strategy; DLM for datalog matrices.

### 6.5 eectuning / community RE

**FACT:** Threads such as “What strategy does my EEC follow?” point users to **calibration look-up tables** (Binary Editor / EEC Analyzer ecosystem historically) mapping catch codes → strategies.  
**FACT:** Specialist RE (e.g. sailorbob) names strategies for uncommon European boxes (**GTAS4** for 1GAA) when US lists fail.

### 6.6 SAD / disassembly

**FACT (practice):** SAD disassembles any valid 806x image; strategy *labels* require a dir/def. Used to **discover** cal structure for new strategies (export paths toward XDF/XLS exist in SAD806x tooling lineage).

### 6.7 What tools do **not** do

- They do not rewrite strategy algorithms when you edit a scalar (unless you inject **patch** code for logging).  
- They do not prove the MCU “accepts” a mismatched strategy — wrong def only mislabels addresses; wrong image on wrong hardware fails in vehicle/checksum/behavior.

---

## 7. Emulator loader requirements

Loaders need **images and CPU fidelity**, not strategy Excel files. Minimum:

| Requirement | Detail |
|-------------|--------|
| Accept raw `.bin` | Headerless strategy+cal image primary format |
| Ignore sidecars | `.xls`, `.cry`, `.xdf`, `.ccf`, SAD dirs — not mapped into CPU space |
| CPU class | 8061 vs 8065 (user flag or heuristic from size / opcodes) |
| Load base | Prefer `base=0x2000` for size ≤ `0xE000`; `base=0x0000` for 64 KiB full-space images |
| Multi-bank map | Explicit bank map for 112/256 KiB dumps; do not invent order |
| Entry | `PC = 0x2000`; optional ROMBANK/BANK context for 8065 |
| Vector smoke test | Words at `0x2010`–`0x201F` even, in ROM range |
| KAM | **Not** in dump — clear or load snapshot |
| Checksum | Let ROM code run; optional skip/patch hook; **no universal algorithm** |
| Strategy/cal boundary | **Not required** for execute; required for checksum docs, def authoring, unit tests of table helpers |
| Integrity | sha256 vs [`./roms/MANIFEST.md`](./roms/MANIFEST.md) |
| ID metadata | Optional sidecar JSON: catch, strategy name, PCMType, load base — for humans, not silicon |

### Loader heuristics (INFERENCE — corpus prior art)

```
if size <= 0xE000:
    load(bin, base=0x2000)
elif size == 0x10000:
    load(bin, base=0x0000)
elif size ≈ 56K / 112K / 256K:
    # BE-style banked image — require bank map for >1 bank
    load_banked(bin, map)
else:
    reject_or_map_file()
```

Post-load: disassemble at `0x2000`; verify vectors; optionally walk cal-pointer count at ~`0x2020` **if** pattern matches known strategy.

### Using defs inside the emulator project (optional)

1. Parse BE/XDF **addresses** for unit tests of scalar decode and table interpolation helpers.  
2. **Never** assume def equations execute on-CPU.  
3. Map code vs cal from **disassembly**, then reconcile with defs.

Full load notes: [`../08-emulator-notes/rom-load-and-bin-format.md`](../08-emulator-notes/rom-load-and-bin-format.md).

---

## 8. How calibrations “attach” in the RE pipeline (summary diagram)

```
 Ford engineering
 ┌──────────────┐     ┌──────────────────┐
 │ Strategy     │     │ Calibration data │
 │ source/code  │     │ (scalars/FNs/tbl)│
 └──────┬───────┘     └────────┬─────────┘
        │  link / mask / OTP   │
        └──────────┬───────────┘
                   ▼
        Production ROM image
        (catch code on sticker)
                   │
        J3 / chip dump → .bin
                   │
     ┌─────────────┼─────────────┐
     ▼             ▼             ▼
  Emulator      BE + .xls      SAD/Ghidra
  (full image)  (edit data)    (find structure)
```

Attachment points:

| Consumer | Attachment mechanism |
|----------|----------------------|
| **MCU** | Single linked image; code loads data by absolute addresses / pointers |
| **Binary Editor** | User opens strategy def then bin; catch code chosen by operator |
| **TwEECer** | Strategy selection + bin/ccf |
| **Emulator** | Load bytes; optional human metadata (catch/strategy names) |
| **Cross-cal compare** | Diff bins of same strategy to locate cal segments |

---

## 9. Open questions (FACT gaps)

1. Exact dump size and load base for EMA-100 **1GAA / 1GAB / BABY**.  
2. Whether 1GAB/BABY are still **GTAS4** or **GTAS6** (or other).  
3. GTAS\* cal pointer layout and checksum algorithm.  
4. Whether any of the three embed ASCII catch/strategy strings.  
5. Full public def availability (sailorbob historical RE / BABY def rumors — not a public URL in this corpus; Moates public list has GHAJ0 Escort only).  
6. Universal multi-bank bank-order standard across dump tools (**UNKNOWN**).  
7. Recover or re-dump stock 1GAA from owner leads (eectuning Paul/Marc) — bins were saved privately; never archived publicly (see [`./roms/MANIFEST.md`](./roms/MANIFEST.md) 2026-08-03 hunt).

When dumps land: update this file, [`./rom-format.md`](./rom-format.md), per-cal notes, and MANIFEST sha256.

---

## 10. Sources

| ID | Source | Use |
|----|--------|-----|
| S1 | Binary Editor Help File (Clint Garrity; local `../10-sources/pdfs/Binary-Editor-Help.pdf`) | Strategy vs cal definitions; banks 56/112/256K; VID; Config; workflow |
| S2 | Binary Editor Getting Started (local `BE-Getting-Started.pdf`) | Same core definitions |
| S3 | Tom Cloud *Technical Notes on the EEC-IV MCU* (1997/1998; local ford_eectec10 / ford_eectch98 PDFs) | Functions/scalars/tables; A9L addresses; cal pointers at ~0x2020; binary-point scaling |
| S4 | GUFB strategy book text (local `GUFB-strategy-book.txt`) | Strategy/cal language; ROM_TO / calid change notes |
| S5 | eectuning.org t=17477 (1GAA → GTAS4, sailorbob; Wayback full-text); t=21282 (GTAS4/GTAS6 spark behavior) | Cosworth strategy naming + private TwEECer dump proof |
| S6 | eectuning t=12638 (“What strategy does my EEC follow?”) | Catch → strategy lookup culture |
| S7 | grandmarq / ludicrous-speed catch-code lists | US catch code catalogs |
| S8 | Moates Ford strategies supported (https://support.moates.net/ford-strategies-supported/) | Lists GHAJ0 Escort Cosworth; **no** GTAS4/1GAA |
| S9 | passionford ANTI/GHAJ0 zip thread | **Non-target** Escort I4 bin+def — do not substitute for BOA |
| S9 | Corpus notes: `./rom-format.md`, `./comparison.md`, per-cal technical-notes, `../07-tools-and-community/definition-formats.md` | Prior synthesis |

Web access dates: 2026-08-03. Cite local PDFs as primary for BE and Cloud claims.
