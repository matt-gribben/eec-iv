# J3 logic-analyser captures (golden bus traces)

| File | Module | Rate | Length | Origin |
|---|---|---|---|---|
| `SD20.LA` | EEC-IV, strategy SD20 (8061) | 50 ns/sample | 32,768 samples (1.64 ms) | Andrew March, Sep 1998 |
| `VFA2.LA` | EEC-V, VFA2, '98 Mustang GT 4.6 2V auto (8065) | 25 ns/sample | 32,768 samples (0.82 ms) | Andrew March, Apr 2000 |

Both captures come from https://github.com/OpenEEC-Project/EECSucka-Archive (`Sucka/sd20.zip`, `Sucka/vfa2.zip`). The originals were meant for the "PCLADEMO" DOS viewer.

## Format (reverse-engineered here)

- **FACT:** `decode_la.py` documents the layout.
- **FACT:** The trailer names 32 channels in J3 order: odd side 31→1, then even side 32→2.
  - The odd-side names are confirmed by the decoded data.
  - The even-side names (PAUSE, RESET, TSTSTB, BS0/BS3, HLOS…) are **labels only**; no data was captured on those channels.
  - The even-side pin functions are confirmed instead by March's working dumpers (EECSucka drives J3-8/10/12/16/22; Son of EECSucka also drives 24/26). **J3-4 = HLOS** comes from his labels and schematic.
- **FACT:** Only the 16 odd-side channels carry data: DI, IT, STB, MB7..0, power, VREF, KA5V. The even side (PAUSE, RESET, BS0/BS3, …) is all-ones (not captured).
- **FACT:** Validated by decoding. The transaction stream is correct 8061 code, e.g. `c3 01 14 02 34` followed on the bus by `DAR←0214` and a two-byte write.

```
python3 decode_la.py SD20.LA 50 --trace   # timing histogram + transaction list
python3 decode_la.py VFA2.LA 25
```

## Uses

- Timing budget for any J3 snooper or emulator: see [`../mbus-protocol.md`](../mbus-protocol.md) §3.
- A test vector for the bus decoder in the J3 interface firmware/gateware: replay these samples through it and compare.
- Emulator milestone M9 (`../../08-emulator-notes/readiness-report.md`): these are short but real MBus traces. The SD20 binary itself is not in the corpus.
