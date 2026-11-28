# Bibliography

Stub bibliography for EEC-IV / 806x research. Add full citations as sources are collected; link filenames under this folder when applicable.

| Cite key | Authors / org | Title | Year | URL or path | Notes |
|----------|---------------|-------|------|-------------|-------|
| ford-pocket-1991 | Ford PECE-LSI | EEC-IV Custom Integrated Circuits Pocket Reference Guide | 1991 | `EEC-IV_hbook/`, Architecture Manual PDF | Primary for 8061/8065 SFR, timing, opcodes, pinouts |
| cloud-eectch98 | Tom Cloud | Technical Notes on the EEC-IV MCU | 1998 | `ford_eectch98.pdf` | Community synthesis; verify vs Ford |
| cloud-eectec10 | Tom Cloud | Technical Notes (earlier draft) | 1997 | `ford_eectec10.pdf` | Precursor to eectch98 |
| sae-820900 | David F. Hagen & Dennis F. Wilkie (Ford Motor Co., Dearborn) | EEC-IV Tomorrow’s Electronic Engine Controls Today | 1982 | DOI [10.4271/820900](https://doi.org/10.4271/820900); [SAE Mobilus](https://saemobilus.sae.org/papers/eec-iv-tomorrows-electronic-engine-controls-today-820900) | OEM design paper; **full PDF not local**. Free: abstract + event metadata. Congress: International Congress on Transportation Electronics, Dearborn, 1982-10-04. Cloud cites but did not hold a copy (1997). See `01-eec-iv-system/sources.md` S3 |
| intel-ap248 | Ira Horden (Intel) | AP-248 Using The 8096 | 1987 | `Using8096.pdf` | MCS-96 ISA shape; not 8061 pinout/SFR |
| wiki-8061 | Wikipedia | Intel 8061 | — | https://en.wikipedia.org/wiki/Intel_8061 | Tertiary overview |
| wiki-mcs96 | Wikipedia | Intel MCS-96 | — | https://en.wikipedia.org/wiki/Intel_MCS-96 | History / commercial family |
| open-eec-docs | OpenEEC-Project | Useful-Docs repository | — | https://github.com/OpenEEC-Project/Useful-Docs | Curated PDF/doc archive |
| kvitek-eec | Pete Kvitek | EEC IV page (tools, dumps) | — | https://www.kvitek.com/ford/ | asm/disasm/sim links |
| sae-j1979-2002 | SAE Vehicle E/E Diagnostic Systems Standards Committee | SAE J1979 APR2002, E/E Diagnostic Test Modes (equivalent to ISO/DIS 15031-5, April 30 2002) | 2002 | `sae-j1979-apr2002.pdf` (7,980,929 bytes, sha256 `83e8544682221c3ddb6b531bfc09ed0f916ef4c52f8fe863a1e6f7a17bb68231`) | Added 2026-11-28 by the owner. The copy incorporated by reference in 40 CFR 86.1806-05(h)(1)(ii) (its first page is the Office of the Federal Register's certificate). OBD-II services \$01-\$09, PID definitions for \$01/\$02, message formats on SAE J1850 among others (TOC p. 3). A scan with no text layer: read page images (`pdftoppm -f <page> -l <page> -png`). Cited as **J1979** by `emulator/docs/plans/scan-tool.md` |

See also topic bibliographies: `../02-processors/8061/sources.md`.
