# Sources — Intel 8096 / MCS-96 context

**Topic research date:** 2026-08-03  
**Method:** Multiple web searches, primary PDF fetch/read (AP-248, 80C196KB guide, Cloud EEC notes), Wikipedia cross-check, local `research/10-sources/` inventory.

Reliability scale: **Primary** (Intel silicon docs) > **Strong secondary** (careful RE with dumps) > **Community compilation** > **Encyclopedia**.

---

## A. Primary / Intel technical literature

| # | Citation | Access | Local path | Reliability | Contains |
|---|----------|--------|------------|-------------|----------|
| I1 | Ira Horden, Intel AP-248 *Using The 8096*, Order 270061-002, Sep 1987 (1996 reprint) | https://www.njohnson.co.uk/pdf/Roland/Using8096.pdf | `../../10-sources/Using8096.pdf` | **Primary** | CPU/I/O overview, memory map narrative, interrupts, HSI/HSO/serial/ADC/PWM, software examples |
| I2 | Intel *80C196KB User’s Guide*, Order 270651-003, Nov 1990 | https://www.syndex.org/kernels/196/27065103.pdf | `../../10-sources/pdfs/80C196KB_Users_Guide_270651-003.pdf` | **Primary** (later family) | Formal addressing modes, PSW flags, full instruction summary, opcode lengths, **state-time tables**, SFR windows, peripheral chapters |
| I3 | Intel 16-Bit Embedded Controller Handbook / 8x9x chapters (1991 et al.) | bitsavers mirrors e.g. `1991_Intel_16-Bit_Embedded_Controller_Handbook.pdf` | not fully mirrored locally | **Primary** | Handbooks, data sheets, AC timing |
| I4 | Intel AP-273 *Developing MCS-96 Applications Using the SBE-96*, 280249-001, Nov 1986 | https://mark-ogden.uk/files/intel/publications/280249-001%20AP-273%20Developing%20MCS-96%20Applications%20Using%20the%20SBE-96-Nov86.pdf | — | **Primary** | Memory map figure, register file description, tool chain examples |
| I5 | Intel AP-466 *Using the 80C196KB* (Sheer) | https://intel-vintage-developer.eu5.org/DESIGN/MCS96/APPLNOTS/27211601.PDF | — | **Primary** | 80C196-focused architecture + ISA notes |
| I6 | MCS-96 Macro Assembler User’s Guide (Intel order ~122048) | cited by AP-248 bibliography | — | **Primary** (tools) | Assembler syntax/modes |
| I7 | 8XC196NP/NU Microcontroller User’s Manual, 272479-003 | bitsavers `components/intel/80196/` | — | **Primary** (late) | Late MCS-96; ISA appendix still useful |

**Note:** Intel’s online MCS-96 support pages are long discontinued (2007 product EOL FAQ archived). Bitsavers + enthusiast mirrors are the practical archives.

---

## B. Ford / EEC-IV related (806x context for deltas)

| # | Citation | Access | Local path | Reliability | Contains |
|---|----------|--------|------------|-------------|----------|
| F1 | Tom Cloud, *Technical Notes on the EEC-IV MCU*, rev ~1998-09-29 | http://www.auto-diagnostics.info/pdf/ford_eectch98.pdf | `../../10-sources/ford_eectch98.pdf`, `eectch98.pdf`, `pdfs/ford_eectch98*.pdf` | **Community compilation** — author disclaimer; valuable but verify | 8061 architecture narrative, pinouts, **opcode rename tables**, interrupt vectors, memory sketch, strategy/tuning extras |
| F2 | Tom Cloud, earlier *Technical Notes* (eectec10), ~1997-11-20 | http://www.merkurencyclopedia.com/EEC-IV/EECTEC10.PDF (historical) | `../../10-sources/ford_eectec10.pdf` | Same as F1, earlier revision | Shorter hardware/ISA comparison |
| F3 | Hagen & Wilkie, SAE 820900 *EEC-IV Tomorrow’s Electronic Engine Controls Today*, 1982 | SAE paywall https://www.sae.org/…/820900 | — | **Primary Ford** (design goals) | System goals; not a CPU opcode manual |
| F4 | Local opcode text adapted from 8096 | — | `../../10-sources/8061_opcodes.txt` | Derived | 8065-oriented opcode grid |

---

## C. Secondary encyclopedic / survey

| # | Citation | Access | Reliability | Notes |
|---|----------|--------|-------------|-------|
| W1 | Wikipedia *Intel MCS-96* | https://en.wikipedia.org/wiki/Intel_MCS-96 | Secondary | Correct high-level ancestry claim; feature list mixed across family members |
| W2 | Wikipedia *Intel 8061* | https://en.wikipedia.org/wiki/Intel_8061 | Secondary | M-Bus, HSI/HSO counts, address map bullets, derivatives |
| W3 | Wikipedia *Ford EEC* | https://en.wikipedia.org/wiki/Ford_EEC | Secondary | EEC-IV/8061 popular summary |
| W4 | Handwiki *Engineering:Intel 8061* | (mirror of Wiki content) | Secondary | Same family of claims |

---

## D. Enthusiast / application summaries

| # | Citation | Access | Reliability | Notes |
|---|----------|--------|-------------|-------|
| E1 | Neil Johnson, Roland W-30 processor page (8097BH) | https://www.njohnson.co.uk/index.php?menu=2&submenu=4&subsubmenu=2&page=1 | Strong secondary digest of AP-248 | Excellent **interrupt vector table**, SFR list, pinout tables transcribed from Intel |
| E2 | eeeGuide *8096 Microprocessor Functional Units* | https://www.eeeguide.com/8096-microprocessor-functional-units/ | Teaching summary | HSI/HSO shared-pin notes |
| E3 | BeagleBoard forum: PRUs to emulate 8061/5 ROM bus | https://forum.beagleboard.org/t/bbb-prus-to-emulate-the-rom-of-fords-intel-8061-5-microcontrollers/453 | Community RE | M-Bus motivation for hardware emulation |
| E4 | StackExchange: 8061 256-byte RAM question | https://electronics.stackexchange.com/questions/529043/… | Discussion | Points at Cloud PDF |
| E5 | Pete Kvitek EEC-IV page | https://www.kvitek.com/ford/ | Index | Links to technical notes, assembler |

---

## E. What was searched but not fully obtained

| Query / target | Result |
|----------------|--------|
| Full original 8096 datasheet OCR on bitsavers | Handbook PDFs exist; not fully re-OCR’d into this corpus beyond AP-248/80C196 |
| SAE 820900 full text | Paywalled; not archived free in-session |
| Official Intel MCS-96 instruction set PDF with all 8096 state times | 80C196 tables used as proxy; classic 8096 absolute state counts partially via marketing (1.0 µs add @ 12 MHz) |
| Silicon-verified 8061 microcode / cycle ROM | UNKNOWN — not public |

---

## F. Recommended reading order for emulator authors

1. This topic’s [technical-notes.md](technical-notes.md) + [8096-vs-8061-delta.md](8096-vs-8061-delta.md)  
2. **I1** AP-248 sections 2.1–2.3 (architecture + I/O concepts)  
3. **I2** chapters 3 (ISA formal) + state tables (timing proxy)  
4. **F1** Cloud hardware + opcode tables (806x deltas)  
5. Cross-check opcodes against real EEC dumps in `../../09-calibrations/`

---

## G. Citation hygiene for this corpus

- Prefer **Intel order numbers** when citing commercial behavior.  
- Prefer **Cloud table numbers** when citing 8061-specific maps, always with disclaimer.  
- Wikipedia claims about ancestry are **accepted** here as consistent with SAE era + Intel product positioning, but not as a substitute for silicon measurement.  
- Never promote Cloud’s “none of this is guaranteed” data to FACT without dump/silicon corroboration.
