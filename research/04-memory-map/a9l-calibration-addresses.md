# A9L / GUFB Public Calibration Addresses

**Catch code:** A9L (1989–93 Mustang 5.0 MAF, manual, common Motorsport conversion ECU)  
**Strategy:** GUFB (SFI-MA class)  
**Primary compilation:** Tom Cloud *Technical Notes* (EECTCH98), from Mike Wesley calibrator demo + Gary Anderson binary table extracts + Bill Lawrance format notes.

**Traced definition (FACT):** the addresses, layouts, inputs and scales the A9L code actually uses are in the GUFB ledger (`research/09-calibrations/GUFB/ledger.toml`: 24 tables, 99 functions, 72 scalars; every calibration lookup the strategy makes has an entry). The evidence (lookup census of every table and curve the strategy reads, listing traces and poke runs) is in [`../05-hardware-io/a9l-definition/`](../05-hardware-io/a9l-definition/README.md). Where this page and that folder disagree, the folder's traced entries win.

**WARNING:** These addresses are **not** valid for CBAZA, DA1, truck strategies, etc. Always pair strategy definition with catch code.

**Dump base note:** Addresses below are **CPU addresses** as used in strategy (typically within `0x2000–0x9FFF` program image for A9L). If your `.bin` is a raw chip dump starting at file offset 0 = CPU `0x2000`, subtract `0x2000` for file offsets. If file offset 0 = CPU `0x0000`, use addresses as-is for the high half. **Verify** against a known A9L binary. **Checked (FACT, 2026-11-19):** Cloud's addresses are file offsets into A9L.bin; CPU = address + `0x2000` (e.g. accel enrichment `0x71CB` → `0x91CB`, base fuel `0x7BF0` → `0x9BF0`), [`../05-hardware-io/a9l-tables-and-idle.md`](../05-hardware-io/a9l-tables-and-idle.md) §7.

---

## 1. Major 2-D tables

| Parameter | CPU addr | Decimal (Cloud `table:`) | Dim | Bytes/val | Scale | Axes |
|-----------|----------|--------------------------|-----|-----------|-------|------|
| Accel enrichment fuel [lb/min] | `0x71CB` | 29131 | 8×7 | 1 | ÷4 | throttle rate vs ECT |
| Startup fuel [A/F] | `0x7C40` | 31808 | 10×8 | 1 | ÷8 | ECT vs time |
| Base fuel [A/F] | `0x7BF0` | 31728 | 10×8 | 1 | ÷8 | ECT vs load |
| Injector timing [crank °] | `0x7160` | 29024 | 10×8 | 1 | ×4 | RPM vs load |
| Injector firing order | `0x71B9` | 29113 | 8×1 | 1 | 1 | injector # |
| Base spark [° BTDC] | `0x7574` | 30068 | 10×8 | 1 | ÷4 | RPM vs load |
| Altitude base spark | `0x75C4` | 30148 | 10×8 | 1 | ÷4 | RPM vs load |
| Limp mode spark | `0x7614` | 30228 | 10×8 | 1 | ÷4 | RPM vs load |
| Injector output port | `0x71B1` | 29105 | 8×1 | 1 | 1 | port map |

**Firing order (A9L / 302):** `1, 3, 7, 2, 6, 5, 4, 8`

### Table storage notes (FACT — Lawrance/Anderson)

- Rows of multi-row tables may be stored **last row first** in ROM.
  - **CONFLICT (A9L code):** the table routine UTabLookUp (0x36EA) stores rows lowest breakpoint first, row-major, with no header ([`../05-hardware-io/a9l-tables-and-idle.md`](../05-hardware-io/a9l-tables-and-idle.md) §0.1). The code wins for A9L. Accel enrichment `0x91CB` is 7 rows (ECT) × 8 columns (Tar), not 8×7 ÷4 lb/min (ledger `table.accel_enrichment`).
- Values are typically unsigned unless format tag says signed.
- Example raw accel enrich first bytes at `0x71C0` region (Cloud hex dump fragment).

---

## 2. Functions (1-D curves, interleaved X/Y)

| Parameter | CPU addr | Decimal `func:` | Length (bytes) | X scale | Y scale |
|-----------|----------|-----------------|----------------|---------|---------|
| EEC load scaling | `0x6C62` | 27826 | 24 | ÷32768 (load) | ÷256 (row ptr) |
| MAF transfer | `0x6DE2` | 28130 | 120 | ÷4096 (V) | ÷4 (kg/h) |
| WOT spark vs RPM | `0x7504` | 29956 | 32 | ÷4 RPM | ÷4 deg (Y signed flag) |
| WOT spark vs ECT | `0x7532` | 30002 | 14 | ×2 ECT | ÷4 deg |
| WOT spark vs ACT | `0x7540` | 30016 | 12 | ×2 ACT | ÷4 deg |
| Accel enrich mult vs TP | `0x71C1` | 29121 | 10 | ×4 A/D | ÷128 mult |
| WOT fuel mult vs RPM | `0x7B80`* | 31616 → `0x7B80` | 32 | ÷4 RPM | ÷128 |
| OL fuel mult vs ACT | `0x7B48` | 31560 | 12 | ×2 ACT | ÷64 |
| Spark vs ACT | `0x74EE` | 29934 | 10 | ×2 | ÷4 |
| Spark vs BP | `0x7528` | 29992 | 10 | ÷8 BP | ÷4 deg |
| Spark rate vs RPM | `0x779C` | 30620 | 12 | ×32 RPM | ÷16 s/deg |
| Min low-speed dwell | `0x7748` | 30536 | 24 | ÷16 V | ÷4 ms |
| Min high-speed dwell | `0x7760` | 30560 | 24 | ÷16 V | ÷4 ms |
| Max dashpot clip | `0x7346` | 29510 | 20 | ÷4 RPM | ÷4096 lb/min |
| Sea-level lugging OL fuel | `0x782A` | 30762 | 28 | ÷4 RPM | ÷128 |
| Altitude lugging OL fuel | `0x7846` | 30790 | 28 | ÷4 RPM | ÷128 |
| Crank fuel PW mult | `0x729A` | 29338 | 24 | ÷8 time | ÷128 |
| Cranking fuel PW vs ECT | `0x787A` | 30842 | 36 | ×2 ECT | ÷256 ms |
| Injector offset vs VBAT | `0x7B30` | 31536 | 24 | ÷16 V | ÷32 |
| OL fuel mult vs RPM | `0x7DE8` | 32232 | 24 | ÷4 RPM | ÷128 |
| Dashpot decrement rate | `0x732A` | 29482 | 28 | ÷4096 | ÷4096 |

\* One prose section also says WOT fuel mult at `7680`; the `func:31616` listing converts to **`0x7B80`**. Prefer **`0x7B80`** until binary-verified.

**Load scaling row pointer** also cited as function entry `0x6CB2` in summary tables — treat `6C62` as function base and `6CB2` as related label; verify in def file.

---

## 3. Scalars and limiters

| Parameter | Addr | Conversion / notes |
|-----------|------|--------------------|
| Idle RPM neutral | `0x704A` | LE word; example `0054h` → 84 × 8 = **672 RPM** |
| Idle RPM drive | `0x704C` | same scaling |
| Half-fuel rev limit ON | `0x7A82` | RPM: LE word / 4 |
| Half-fuel rev limit OFF | `0x7A84` | |
| Speed limiter A ON | `0x7A86` | `FFh` = off; else value/2 → MPH (reported) |
| Speed limiter A OFF | `0x7A87` | |
| Speed limiter B ON | `0x7A88` | |
| Speed limiter B OFF | `0x7A89` | |
| PIP filter | `0x7C16` | affects rev limit behavior |

Scalars without published absolute addresses in Cloud (names only): injector size/slope, min PW, global OL fuel mult, ACT adaptive min/max, DFSO thresholds, CID, #HEGO, WOT TPS breakpoint, EGR mult/type, thermactor presence, max spark retard, cooling fan ECT, manifold volume, etc. These appear in GUFB definition / Binary Editor `.def` files.

---

## 4. Cal pointer region (near reset)

**FACT (Cloud):** Look for cal pointers in ~30–50 bytes after `0x2000`.

Example structure discussed for A9L-class:

```
2020: count (e.g. 08)
2022+: word pointers → linked list of cal segments
        e.g. 8C00, 8E5A, 8FD6, 93A8, 9430, 97A8, 9A7E, 9E5A
```

Each segment may begin with a pointer to the next (linked list), then functions/maps/scalars.

---

## 5. Interpolation

**FACT (Cloud):** EEC uses **4-point interpolation** on tables (bilinear-style between cells).

---

## 6. Related non-A9L example (DA1)

| Item | Addr |
|------|------|
| Fuel table | `0x7ABE` (10×8) |
| WOT ignition | `0x7CC0` (4×8) |
| Part-throttle tables | `0x7CE0`, `0x7D30`, `0x7F08` (10×8) |

---

## 7. Emulator / RE use

1. Load A9L dump with correct base.
2. Patch or log table reads at addresses above to validate fuel/spark paths.
3. Do not apply A9L addresses to CBAZA (T4M0/U4P0) or truck strategies without a matching def.
4. Prefer official GUFB parameter names (FN###) from strategy book when correlating to Binary Editor.
5. The full traced A9L definition and its census: [`../05-hardware-io/a9l-definition/README.md`](../05-hardware-io/a9l-definition/README.md).
