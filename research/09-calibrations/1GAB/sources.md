# 1GAB — Sources

Access date: **2026-08-03**.

## Application identity

| # | Source | URL | Contribution |
|---|--------|-----|--------------|
| S1 | ATC Drivetrain UK — Scorpio Petrol ECU | https://www.atcdrivetrain.co.uk/c/ford-scorpio-petrol-ecu | **FACT:** 1GAB, EMA-100, Cosworth 24V 2.9, 91–93; OE/VM AA/AB pairing; ATP XEF1GBAB |
| S2 | Car Electronics UK — EMA-100 | https://carelectronicsuk.com/products/ford-scorpio-ecu-ema-100repair-service | **FACT:** 1GAB listed with 91GB-12A650-AA / AB |
| S3 | xanthefin EEC-IV list | https://xanthe.cc/?lang=en&a=09 | **FACT:** 1GAB → 91GB-12A650-AB, EMA-100, Scorpio Cosworth 2.9, 91–93. Live URL dead 2026-11-25 (unrelated home page); Wayback 20260312044215 of `?lang=fi&a=09` (https://web.archive.org/web/20260312044215/http://xanthe.cc/?lang=fi&a=09) holds the row. |
| S4 | Locost Builders — EEC-IV module testing | https://www.locostbuilders.co.uk/viewthread.php?tid=215236 | Quotes ATC-style 1GAB / EMA-100 row |

## Family / BOA vs BOB

| # | Source | URL | Contribution |
|---|--------|-----|--------------|
| S5 | Ford Scorpio forum advice thread | https://www.fordscorpio.co.uk/cgi-bin/yabb/YaBB.pl?board=Advice;action=display;num=1311583536 | Common BOA catches: BABY, 1GAA, 1GAB |
| S6 | eectuning GTAS4 (1GAA peer) | https://eectuning.org/forums/viewtopic.php?t=17477 | Strategy context for sibling catch 1GAA |

## Hardware still in the wild

| # | Source | URL | Contribution |
|---|--------|-----|--------------|
| S7 | ford-board.de — Cosworth BOA idle/misfire | https://www.ford-board.de/threads/cosworth-boa-bj-1994-unruhiger-leerlauf-aussetzer-bis-2500rpm.43931/ | **FACT:** hobbyists list spare **1GAB** (BOA) and **BABY** / **91GB-12A650-AC** modules — acquisition targets, not dumps |

## Dump status (hunt 2026-08-03)

| # | Search | Result |
|---|--------|--------|
| D1 | Public web / GitHub / archive.org for 1GAB.bin | **Not found** |
| D2 | Reman / repair sites | Hardware only, no firmware download |
| D3 | eectuning Cosworth threads | Strategy discussion centers on **1GAA**; no 1GAB-hosted bin |
| D4 | Do-not-substitute check (ANTI/GHAJ0) | Escort I4 only — not 1GAB |

Full hunt log: [`../roms/MANIFEST.md`](../roms/MANIFEST.md).

## Internal

- [`../1GAA/sources.md`](../1GAA/sources.md) — richer strategy citations (GTAS4)
- [`../roms/MANIFEST.md`](../roms/MANIFEST.md)
- [`../../08-emulator-notes/rom-load-and-bin-format.md`](../../08-emulator-notes/rom-load-and-bin-format.md)
