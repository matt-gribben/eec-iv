# 1GAA — Technical Notes

**Catch code:** 1GAA  
**Access date for web sources:** 2026-08-03  
**Labeling:** **FACT** | **INFERENCE** | **UNKNOWN** | **CONFLICT**

> **Update 2026-11-30: the image is held.** The owner supplied it: [`../GTAS4/roms/1GAA.bin`](../GTAS4/roms/1GAA.bin), with the traced ledger [`../GTAS4/ledger.toml`](../GTAS4/ledger.toml) and the research note [`../../05-hardware-io/boa-definition/`](../../05-hardware-io/boa-definition/). Where this page (written before any dump) and the trace disagree, the trace and the ledger stand.

---

## 1. Identity

| Field | Value | Confidence |
|-------|-------|------------|
| Catch code (sticker) | **1GAA** | **FACT** |
| OE / engineering part | **91GB-12A650-AA** | **FACT** |
| Hardware / module type | Ford EEC-IV **EMA-100** | **FACT** |
| Reman / ATP ref | XEF1GBAA (ATC Drivetrain) | **FACT** |
| Strategy (Ford internal name) | **GTAS4** (community RE attribution) | **FACT** (sailorbob on eectuning) |
| Processor class | **8061** EEC-IV (single-bank era) | **INFERENCE** (standard EEC-IV; not EEC-V 8065 multi-bank) |
| ROM dump (this repo) | **None** | **FACT** |

Internal chip markings reported by a TwEECer user dumping a 1GAA box (eectuning t=17477):

- Catch / labels: `1GAA`, `91GB-12A650-AA`, `91GB-AA`
- On-chip markings cited: `1A04230`, `1GAA`, `FORD 90`, `413C356`, `3B1C15` (as read by owner)

Treat chip date/lot strings as **FACT for that unit only**; do not generalize without more samples.

---

## 2. Vehicle application

### FACT

- **Vehicle:** Ford **Scorpio Cosworth** (UK also sold as **Granada Scorpio** / Granada Cosworth era) with **2.9 litre 24-valve Cosworth V6**.
- **Engine family code:** **BOA** (early 24V Cosworth V6; ~195 bhp class — commonly cited in enthusiast literature).
- **Model years listed by reman suppliers:** **1991–1993**.
- **Market:** **European** (UK + mainland Europe). Not a US-market Mustang/truck calibration.
- **Fuel / ignition context (community + conversion guides):** multi-point EFI with **EDIS-6** distributorless ignition; owners wire PIP/SAW between EEC and EDIS. Not carbureted; not batch-fire truck SD in the US sense.

### INFERENCE

- Calibrations are oriented toward **automatic-transmission / emissions-economy** stock use; conversion tuners note stock BOA EECs are “set up for automatics and fuel efficient, not for power” (eectuning user, 1GAA dump thread).
- **No PATS** immobiliser on these 91–93 BOA EEC-IV units (Retro Rides: neither 1GAA nor BABY cars in that report had PATS).

### UNKNOWN

- Exact transmission variants coded in 1GAA (A4LD / others) without disassembly of a dump.
- Exact injector flow rating and MAF transfer function without tables from a def/bin.
- Whether 1GAA is always manual-capable or requires coding changes for MT swaps.

---

## 3. Strategy base (GTAS4)

### FACT

- **sailorbob** (eectuning.org, 2010-12-14, thread *how can i find out what strategy to use?*): for ECU marked **1GAA** / **91GB-12A650-AA**, “It uses the **GTAS4** strategy.”
- Same forum circle later stated Cosworth strategy behavior is “the same as **GTAS4** and **GTAS6**” (thread t=21282).
- US community strategies (GUFB / A9L, CBAZA, etc.) **do not** apply; Binary Editor / CalEdit will not open the bin usefully without a **European Cosworth / GTAS*** definition.

### FACT (tuning behavior reported on 1GAA)

From eectuning *WOT spark advance on 2.9 Cosworth engine* (t=21282), TwEECer user on **1GAA**:

- Strategy “is not really known” relative to US EECs; Mike (TwEECer) was reverse-engineering it.
- Spark path involves dual option sets gated by **WOT_SW**:
  - Path A: FN131, FN133, FN134/FN134_ALT, FN135, KWS1
  - Path B: FN904A, FN905A, FN901, FN1121, FN1124, FN1133 variants, Y, KPS1
- Normalization functions **FN070** (RPM), **FN071** (load) map engineering axes to table row/column indices (t=21283).
- decipha: Euro/Aussie spark often min-of sea-level/alt/borderline knock style, WOT uses alternate WOT functions — similar high-level pattern to **GSALI**-class US defs, but **addresses/names differ**.

### UNKNOWN

- Full GTAS4 scalar/table map and checksum algorithm (no public complete def in archives searched).
- Whether 1GAB/BABY are still GTAS4 or a GTAS6 revision.

---

## 4. Hardware interchange

### FACT

- Retro Rides (2012): **no physical difference** between early and late **BOA** ECUs; **1GAA and BABY are interchangeable** on the same loom when wiring is correct (field swap test).
- Modules are classic **60-pin EEC-IV** with **J3** service port (TwEECer dumps of 1GAA confirmed).

### INFERENCE

- 1GAB sits in the same hardware shell (EMA-100) and part family; expect same pinout and J3 dump procedure.

---

## 5. ROM image / dump

| Item | Status |
|------|--------|
| Public direct download URL | **None found** (reconfirmed 2026-08-03 dump hunt) |
| Private owner dumps (historical) | **FACT:** ≥2 TwEECer users (Paul 2010 t=17477; Marc 2014 t=21282) saved/worked 1GAA bins — **not published** |
| Expected acquisition method | J3: TwEECer RT “save bin”, Moates QH/F2E box read from EMA-100 stickered **1GAA** |
| Expected size class | **UNKNOWN** — no public size/sha256 report; EEC-IV often 32 / 56 / 64 KiB tool images (see [`../rom-format.md`](../rom-format.md)) |
| sha256 in this repo | **N/A** — file not present |
| GTAS\* def file | **UNKNOWN** public URL; Moates published list has **GHAJ0** (Escort) only, not GTAS4 |

**Do not invent size or checksum.** When a dump is obtained, record it in [`../roms/MANIFEST.md`](../roms/MANIFEST.md).

**Do not use** Escort **ANTI/GHAJ0** bins as stand-ins (passionford zip is a different strategy/engine).

### Emulator load (when dump exists)

Cross-link: [`../../08-emulator-notes/rom-load-and-bin-format.md`](../../08-emulator-notes/rom-load-and-bin-format.md), [`../../04-memory-map/`](../../04-memory-map/).

1. Assume **8061** single-bank unless bin size indicates multi-bank 8065.
2. Load raw image at **`0x2000`** if size ≤ `0xE000`; if 64 KiB full-space dump, load at `0x0000`.
3. Validate vectors at **`0x2010`–`0x201F`**, entry at **`0x2000`**.
4. Disassemble with SAD / Ghidra-806x ([`../../03-instruction-set/`](../../03-instruction-set/)).
5. KAM **not** in dump — clear at `0x0A00` for cold start tests.

---

## 6. Fuel / emissions / sensors (application level)

| Topic | Assessment |
|-------|------------|
| Injection | Multi-point EFI on Cosworth 24V; sequential vs bank-fire **UNKNOWN** without disassembly (INFERENCE: late early-90s Euro SEFI-capable EEC-IV, six injectors + EDIS-6) |
| Air metering | **UNKNOWN** (MAF vs SD for BOA Cosworth — do not assume Mustang MAF; verify against vehicle) |
| Ignition | **EDIS-6** (FACT for BOA conversions and Retro Rides wiring discussions) |
| Catalyst / closed loop | **UNKNOWN** per-cal (years 91–93 span cat markets) |
| Adaptive / KAM | Standard EEC-IV KAM region applies ([`../../04-memory-map/kam-and-adaptive.md`](../../04-memory-map/kam-and-adaptive.md)) |

---

## 7. Tooling notes

| Tool | 1GAA status |
|------|-------------|
| TwEECer CalEdit | Can **read/write bin** from J3; useful editing **requires strategy def** (GTAS4) — scarce |
| Binary Editor + Moates QH | Preferred modern stack if a **GTAS4/GTAS6 def** is obtained (sailorbob historical RE) |
| US A9L/GUFB defs | **Not applicable** |
| SAD | Will disassemble any valid 806x bin; no strategy labels without dir file |

Facebook community note (2024): sailorbob reportedly produced defs for Cosworth BOA **BABY** — contact via eectuning; **not** a public file URL.

---

## 8. Open questions

1. Confirm processor die / crystal and ROM device size from opened EMA-100 PCB photos.
2. Obtain verified 1GAA.bin + sha256 from at least two independent modules.
3. Confirm GTAS4 vs GTAS6 for 1GAB/BABY by string/signature search in bins.
4. Map checksum range and algorithm from boot code.
5. Resolve air-metering (MAF/MAP) and injector pulse model from hardware + disassembly.

---

## 9. Cross-links

- [`./sources.md`](./sources.md)
- [`../comparison.md`](../comparison.md)
- [`../rom-format.md`](../rom-format.md)
- [`../../08-emulator-notes/`](../../08-emulator-notes/)
- [`../../04-memory-map/`](../../04-memory-map/)
- [`../../03-instruction-set/`](../../03-instruction-set/)
