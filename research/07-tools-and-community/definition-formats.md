# Definition Formats — Strategy Files, XDF, DEF, ADX

**Audience:** RE and emulator mapping of calibration structure.  
**Cross-links:** [technical-notes.md](./technical-notes.md), [tables.md](./tables.md), [`../09-calibrations/`](../09-calibrations/).

---

## 1. Conceptual model (all tools)

```
┌─────────────────────────────────────────────────────────────┐
│  Strategy (Ford): executable code + fixed structure         │
│  Community "definition": map of cal parameters in the bin │
└─────────────────────────────────────────────────────────────┘
                              │
          ┌───────────────────┼───────────────────┐
          ▼                   ▼                   ▼
   BE strategy.xls      TunerPro .xdf       EEC Editor .def
   (+ payload for log)  (+ .adx for stream) (+ DLM for log)
          │                   │                   │
          └───────────────────┴───────────────────┘
                              ▼
                     Calibration .bin (catch code)
```

**FACT:** Community definitions do **not** rewrite strategy algorithms; they name and scale **data** the strategy already uses (and optionally inject **patch code** for logging).

**INFERENCE:** Incomplete definitions can still produce a valid bin for the processor; they only limit human editing surface. Emulator needs the **full** ROM image, not the definition.

---

## 2. Binary Editor strategy (Excel)

### 2.1 File placement and type

- **FACT (BE Help §7):** Strategies live under install `Def\` (aka Strategies). Template files: `Strategy_Template.XLS` / function template naming varies in docs.
- **FACT:** Free strategies are Excel 2003–2007 `.xls`. Cells must remain **text** format; formatting changes can break parse.
- **FACT:** Encrypted strategies use `.cry` and require registration (author + machine code).

### 2.2 Scalars sheet

| Field | Role |
|-------|------|
| KEY | Unique internal link name (not always shown in UI) |
| PID | Strategy-book style name or `SCALxxx` |
| Parameter | Human description |
| Address | `0x0000` form; multi-address via commas (read first, write all) |
| Bytes | 1, 2, or 4 (4 + signed → IEEE float) |
| Signed | TRUE/FALSE |
| DecimalPL | Display decimals |
| Equation | Scale raw → engineering (`X`, `X/512`, bit `B0`…`B3`) |
| Min / Max | UI clamps |
| EnumName / EnumVal | Enumerations; ARRAY special case |
| Level / Level2 | Filters 1–120 |
| ParentPID / ParentVal | Conditional visibility |

**Emulator note:** Equations encode **fixed-point conventions** used throughout Ford calibrations (e.g. divide by 512). Wrong equation ≠ wrong CPU behavior—only wrong human display—unless patching from scaled values.

### 2.3 Functions sheet

X–Y curve tables: separate X/Y addresses, equations, units, payload tags for live trace, optional parent visibility.

### 2.4 Tables sheet

2-D maps:

- `Address`, `Rows`, `Cols`, `Bytes`, `Signed`, `ZEquation`
- `YlabelLink` / `XlabelLink` → KEY of function defining axis breakpoints
- `Config` bitfield: bit1 column-major, bit2 invert row headers

**Emulator relevance:** Column-major vs row-major affects how walkers in strategy code index tables; verify against disassembly when implementing table lookup helpers for tests.

### 2.5 Payload / TwEECer / QHorse

- **Payload:** list of loggable tags (address may include bank nibble form `0xBFFFF`).
- **TwEECer:** raw patch bytes + `PollingAddress`, `32BytePayload` flag (16 params default vs 32-byte mode).
- **QHorse:** patch for **internal** RAM shadow; `DatalogOffset`; `LTMTB1/2` KAMRF table bases; `AutoGenerate` patch option; QH RAM bank 0–3.

**FACT (BE Help §7.7):** QH can monitor external RAM without patch; internal 8061/8065 register file space needs processor-assisted copy.

### 2.6 Config sheet

Critical fields:

| Parameter | Meaning |
|-----------|---------|
| ChecksumStartX / EndX | Per-bank checksum windows |
| ChecksumStore | Scalar PID receiving checksum (often `ROM_TO`) |
| PCMType | `EEC_32K`, `EEC_56K`, `EEC_88K`, … |
| EEC | Bank-prefixed addressing enable |
| LTMTB1 / LTMTB2 / RF_KAMRF | Learned fuel table bases |
| BINSave | Whether encrypted def allows saving `.bin` |
| BypassLicense | `.cry` full unlock flag (author tooling) |

**Emulator:** Checksum algorithms and store locations must match strategy when validating patched ROMs; BE’s Config is a **hint**, not silicon truth—confirm in disassembly.

---

## 3. TunerPro XDF

### 3.1 Role

**FACT:** XDF (XML Definition File) describes categories, constants, tables, and conversion math for a binary image. TunerPro is multi-OEM; Ford is one family.

### 3.2 Quality disclaimer

**FACT (tunerpro.net download page):** Definitions are community-supplied; author only validates his own GM `$6E` fully; **use at own risk**.

### 3.3 Local sample

- Path: [`../10-sources/GUFB.xdf`](../10-sources/GUFB.xdf) (~497 KB, ASCII/XML-ish with long lines).
- Catalog applications: A9L, A9M, A3M series, Cobra X3Z, etc.

### 3.4 ADX

**FACT:** TunerPro RT v5 uses ADX for datastream / realtime definitions (including QH on Ford when available). Separate from XDF.

**UNKNOWN:** Full Ford QH ADX field documentation in public form—see [open-questions.md](./open-questions.md).

### 3.5 Conversion path

**FACT (SAD806x source tree):** Classes `SADXdf.cs`, `SADXls.cs`, `SQLite806xToolsTunerPro*.cs` indicate a pipeline from disassembly projects toward TunerPro and BE exports—useful for building defs from RE rather than hand-mapping alone.

---

## 4. EEC Editor DEF / DLM

**FACT (Moates):**

- Definitions under `C:\Program Files\EEC Editor\definitions\` (one file per strategy).
- Datalogging matrices under `...\dlms\`.
- Per-strategy purchase; EEC-IV edit ~$20 + DLM ~$25 (historical pricing).
- Long list of strategies with “edit only” vs “edit AND datalog” (see [tables.md](./tables.md) / Moates page).

**UNKNOWN:** Detailed DEF file grammar (not fully documented in sources opened this pass). Treat as proprietary structured text; reverse from samples if needed.

---

## 5. TwEECer CalEdit formats

**FACT:**

- CalEdit/CalCon free with TwEECer.
- Saves proprietary `.ccf` (not directly loadable into BE without upload/round-trip via hardware—community reports).
- Stock calibrations distributed as familiar catch-code bins for supported strategies.
- Strategy selection in CalEdit must match host PCM strategy.

**INFERENCE:** CCF likely stores cal deltas + metadata + patch; not a full alternate ISA.

---

## 6. Cross-tool interoperability

| From → To | Practical path |
|-----------|----------------|
| BE bin ↔ TunerPro bin | Same raw image if addresses match; **defs differ** |
| BE.xls → XDF | Manual or SAD806x export tools |
| TwEECer ccf → BE | Hardware upload / extract; not file-native |
| Strategy book PID names → any def | Naming convention source of truth for human labels |
| SAD symbols → def | Best RE workflow for new strategies |

**Checksum:** Tools recalculate/write checksum fields when saving; emulators loading dumps should either disable check or implement exact algorithm per strategy.

---

## 7. Licensing notes for research

| Artifact | Research use note |
|----------|-------------------|
| Free BE `.xls` | Shipped with BE install; redistribution rights unclear—prefer cite + local private copy |
| Paid `.cry` | Author-licensed; do not share unlock materials |
| Community XDF | Often shared freely; respect author removal requests on tunerpro.net |
| Ford strategy books | Copyright FoMoCo; archival study only |
| ROM dumps | Copyright/binary licensing; keep private for RE |

---

## 8. Emulator checklist using definitions

1. Load raw bin (correct size/bank layout).
2. Map **code** vs **cal** regions from disassembly, not only from def.
3. Use def addresses to unit-test **table lookup** and **scalar decode** helpers.
4. Do **not** assume def equation is used by the MCU—MCU uses its own code paths.
5. For QH-like external ROM models, implement PROM-disable and external decode as in J3 hardware notes ([hardware-tools.md](./hardware-tools.md)).
