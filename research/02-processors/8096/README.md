# Intel 8096 / MCS-96 family (context for 8061/8065)

## Purpose

Public MCS-96 / 8096 architecture notes that **inform** reverse-engineering and emulation of Ford’s custom **8061** and **8065** cores used in EEC-IV. This folder is **not** a substitute for 806x-specific notes: commercial 8096 docs transfer only where the CPU core, ISA encoding, and RALU behavior match.

**Labeling convention used throughout this topic**

| Tag | Meaning |
|-----|---------|
| **[MCS-96]** | Generic commercial MCS-96 / 809x / 80C196 fact from Intel literature |
| **[8061/8065]** | Ford custom part (or community RE of EEC-IV silicon) |
| **[TRANSFER]** | MCS-96 fact believed to apply to 806x CPU core with high confidence |
| **[DO NOT ASSUME]** | 8096 feature that differs on EEC-IV or is unproven on 806x |
| **FACT** / **INFERENCE** / **UNKNOWN** | Evidence grade |

## Key questions this area answers

1. What is the ancestry: 8061 → commercial MCS-96, or the reverse?
2. Which ISA, addressing-mode, RALU, and flag behaviors transfer to 8061/8065?
3. Where do bus, reset/vector map, HSI/HSO, ADC, and packaging **diverge**?
4. What state-time / cycle model must an emulator implement (and which clock divide applies)?
5. Which Intel PDFs are primary for filling 806x documentation gaps?

## Navigation

| File | Contents |
|------|----------|
| [technical-notes.md](technical-notes.md) | Deep architecture, ISA ancestry, peripherals, 806x delta, emulator notes |
| [tables.md](tables.md) | Memory maps, SFR lists, interrupt vectors, opcode maps, timing tables |
| [sources.md](sources.md) | Bibliography, local paths under `../../10-sources/`, reliability notes |
| [open-questions.md](open-questions.md) | Conflicts, unknowns, next verification steps |
| [8096-vs-8061-delta.md](8096-vs-8061-delta.md) | Side-by-side commercial vs Ford differences |

## Sibling research dirs

- [`../8061/`](../8061/) — Ford 8061 EEC-IV core
- [`../8065/`](../8065/) — banked/expanded 8065
- [`../../03-instruction-set/`](../../03-instruction-set/) — shared ISA / opcode work
- [`../../04-memory-map/`](../../04-memory-map/) — EEC address spaces, KAM, banks
- [`../../05-hardware-io/`](../../05-hardware-io/) — HSI/HSO, PAT, sensors, TFI
- [`../../08-emulator-notes/`](../../08-emulator-notes/) — implementation targets
- [`../../10-sources/`](../../10-sources/) — local PDFs (AP-248, eectch98, 80C196KB guide)

## One-paragraph takeaway

**FACT:** MCS-96 commercial silicon (8095/8096/8097 and later 80C196) is a pin-shared, conventional-bus derivative of the Ford-specific **Intel 8061** designed for EEC-IV. The **register-to-register RALU**, **256-byte register file with zero register**, **six addressing modes**, and **most opcode encodings** are the transferable core. **DO NOT ASSUME** 8096 MUX bus timings, reset @ 2080H, 4/6 HSI/HSO channel counts, SFR layouts, interrupt vector base, or `RST`/`BR` opcode meanings when building a 8061/8065 ROM emulator—those are the documented deltas.
