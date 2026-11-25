# 1GAA — Sources

Access date for all URLs unless noted: **2026-08-03**.

## Primary application identity (part number / catch code)

| # | Source | URL | What it contributes |
|---|--------|-----|---------------------|
| S1 | ATC Drivetrain UK — Ford Scorpio Petrol ECU list | https://www.atcdrivetrain.co.uk/c/ford-scorpio-petrol-ecu | **FACT:** 1GAA = Scorpio Cosworth 24V 2.9L, 91–93, EEC-IV EMA-100, 91GB-12A650-AA |
| S2 | Car Electronics UK — EMA-100 repair listing | https://carelectronicsuk.com/products/ford-scorpio-ecu-ema-100repair-service | **FACT:** same mapping for 1GAA / 1GAB / BABY |
| S3 | xanthefin EEC-IV list | https://xanthe.cc/?lang=en&a=09 | **FACT:** catch 1GAA, part 91GB-12A650-AA, EMA-100, Scorpio Cosworth 2.9, 91–93; strategy field blank (`#####`). Live URL dead 2026-11-25 (unrelated home page); Wayback 20260312044215 of `?lang=fi&a=09` (https://web.archive.org/web/20260312044215/http://xanthe.cc/?lang=fi&a=09) holds the row. |
| S4 | ATC product page EMA-100 (1GAA) | https://www.atcdrivetrain.co.uk/p/ford-scorpio-petrol-ecu/ford-scorpio-petrol-ecu-eec-iv-ema-100-3.html | Reman SKU XEF1GBAA |

## Strategy / tuning community

| # | Source | URL | What it contributes |
|---|--------|-----|---------------------|
| S5 | eectuning — “how can i find out what strategy to use?” | https://eectuning.org/forums/viewtopic.php?t=17477 (Wayback full-text verified 2026-08-03) | **FACT:** Paul (NL) TwEECer RT J3 **saved .bin** from Scorpio 2.9 Cosworth; stickers **1GAA** / **91GB-12A650-AA**; chip marks `1A04230`, `1GAA`, `FORD 90`, `413C356`, `3B1C15`; **sailorbob:** “It uses the **GTAS4** strategy.” **No attachment.** |
| S6 | eectuning — “WOT spark advance on 2.9 Cosworth engine” | https://eectuning.org/forums/viewtopic.php?t=21282 (Wayback 2018/2022) | **FACT:** Marc (NL) TwEECer-tuning **1GAA**; dual WOT path FN131 vs FN904A / WOT_SW; mpaton/cgrey8 suggest sailorbob def + BE; Marc: “Sailorbob said my strategy works the same as the **GTAS4** and **GTAS6** strategy.” Mike (TwEECer) RE mentioned. **No hosted bin.** |
| S7 | eectuning — “RPM and load normalize functions” | https://eectuning.org/forums/viewtopic.php?t=21283 | Sibling of S6 (same OP/sig: “Using a TwEECer to tune the 1GAA strategy”); **FACT:** body read 2026-11-25 (live page, guest): Marc, 2014-12-22, 'When looking at the spark tables (FN901, FN904A, etc.) in CalEdit'; 'These functions have RPM (FN070) and load (FN071) on the X-axis'; signature 'Using a TwEECer to tune the 1GAA strategy on the 2.9 24v.' **No attachment.** |
| S12 | Moates — Ford strategies supported | https://support.moates.net/ford-strategies-supported/ | **FACT:** public list has **GHAJ0 – 2.0L Escort Cosworth**; **no GTAS4/GTAS6/1GAA**. States European models “quite lacking.” |

## Hardware interchange / BOA context

| # | Source | URL | What it contributes |
|---|--------|-----|---------------------|
| S8 | Retro Rides — BOA Cosworth ECU wiring | https://forum.retro-rides.org/thread/123146/boa-cosworth-ecu-wiring | **FACT:** 1GAA (K-reg) vs BABY (L-reg); no PATS; EDIS-6; **interchangeable** ECUs when loom correct |
| S9 | Ford Scorpio forum (BOB wiring / BOA catch list) | https://www.fordscorpio.co.uk/cgi-bin/yabb/YaBB.pl?board=Advice;action=display;num=1311583536 | Community: common BOA catches **BABY, 1GAA, 1GAB**; BOB uses different codes (e.g. EXIT) |

## Engine / conversion context (secondary)

| # | Source | URL | What it contributes |
|---|--------|-----|---------------------|
| S10 | auto-tat Cosworth BOA parts list | https://auto-tat.co.uk/Cosworth%20BOA%20-%20Parts%20List.html | BOA swap context; need loom + ECU from donor |
| S11 | PistonHeads / general BOA vs BOB powertrain notes | (various enthusiast threads) | BOA ~195 bhp early; BOB later higher output — secondary |

## Dump status (hunt 2026-08-03)

| # | Source | Result |
|---|--------|--------|
| D1 | GitHub / web / archive.org CDX for `1GAA.bin`, `GTAS4`, `91GB-12A650` | **No public binary** |
| D2 | eectuning S5/S6 (owner J3 dumps) | Bins **existed on owners’ machines**; **never hosted**; size/sha256 **UNKNOWN** |
| D3 | passionford sailorbob GHAJ0/ANTI zip | **Escort Cosworth I4** — **not** 1GAA; do not substitute |
| D4 | Moates strategy list (S12) | No GTAS\* def published there |
| D5 | Internet Archive advanced search `1GAA`/`GTAS4`/`91GB-12A650` | No ROM collections |

Full query log + owner-lead table: [`../roms/MANIFEST.md`](../roms/MANIFEST.md).

## Internal corpus

- [`../roms/MANIFEST.md`](../roms/MANIFEST.md)
- [`../../08-emulator-notes/rom-load-and-bin-format.md`](../../08-emulator-notes/rom-load-and-bin-format.md)
- [`../../07-tools-and-community/definition-formats.md`](../../07-tools-and-community/definition-formats.md)
- [`../../04-memory-map/technical-notes.md`](../../04-memory-map/technical-notes.md)
