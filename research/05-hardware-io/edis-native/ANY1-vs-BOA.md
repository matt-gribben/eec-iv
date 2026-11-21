# ANY1 against the Cosworth BOA and BOB

**Status:** 2026-11-21, branch `any1-e4`. Labels: FACT, INFERENCE, UNKNOWN, CONFLICT.
The question: how close is ANY1 (`v3-58665f2f`, the first native EDIS strategy with a full
engine profile, [ANY1.md](./ANY1.md)) to the Scorpio Cosworth 2.9 24V engines, so that its E4
profile can stand in for them until a dump exists?

No BOA or BOB image is in the repo (FACT: `../../09-calibrations/1GAA/technical-notes.md` §5,
`1GAB` and `BABY` the same; the BOB catch code EXIT is not held either). Everything on the BOA
side is therefore documentary, and nothing on it can be checked against code. ANY1's side is
FACT from its listing and runs unless marked.

Sources for the BOA and BOB side:
- [1GAA], [1GAB], [BABY]: `../../09-calibrations/<catch>/technical-notes.md`; [CMP]:
  `../../09-calibrations/comparison.md`; [EDIS]: `../edis.md` §10 and
  `../edis-research/2026-11-19-edis-sources-report.md`.
- [WP-V6]: Wikipedia, "Ford Cologne V6 engine" (2.9 Cosworth BOA and BOB section), read
  2026-11-21: https://en.wikipedia.org/wiki/Ford_Cologne_V6_engine
- [FS]: fordscorpio.co.uk, "24 valve" page, read 2026-11-21: https://fordscorpio.co.uk/24valve.htm
- [WP-EDIS]: Wikipedia, "Ford EDIS": https://www.wikipedia.org/wiki/Ford_EDIS
- [RR]: Retro Rides forum, "boa cosworth ecu wiring":
  https://forum.retro-rides.org/thread/123146/boa-cosworth-ecu-wiring

## 1. BOB is not an EEC-IV engine

- **CONFLICT with the request's framing** ("BOA/BOB, EEC-IV EMA-100"). The corpus already says
  BOB is EEC-V: `../../09-calibrations/strategy-catalog.md`, section "Scorpio Cosworth 2.9 24V BOB
  (EEC-V)", and `../../../emulator/docs/plans/evidence/eec-v/eec-v-targets-report.md` §1 ("BOB
  is EEC-V, and it still uses an external EDIS-6"), both quoting [FS]: "The new extended EEC V
  engine management system with sequential multipoint fuel injection was fitted". The BOB
  catch codes are EXIT and TACK from one owner's post (INFERENCE there), and the one traced BOB
  strategy is ABAR0/ABAT0 (strategy catalogue). [WP-V6] dates BOB to the restyled 1995 Scorpio
  with a fully electronic A4LDE.
- Consequence: ANY1 is an EEC-IV 8061 strategy and E4 is EEC-IV work. ANY1 can stand in for the
  BOA (EEC-IV EMA-100, GTAS4 by [1GAA]). For the BOB it can stand in for the engine and the
  external EDIS-6, which BOB keeps, but not for the strategy (INFERENCE).

## 2. Axis by axis

| Axis | ANY1 (FACT unless marked) | BOA (1GAA/1GAB/BABY) | Nearer match | What a J3 dump settles |
|---|---|---|---|---|
| Module and CPU | 8061, one bank, 56 KB image, checksum 0x2000-0xDFFE | EMA-100, 60-pin, J3 (FACT [1GAA] §4); 8061 INFERENCE; size UNKNOWN | same class (INFERENCE) | size, bank layout, checksum: the identity key and `code.sig` |
| Strategy | 58665f2f; code layout of its own (SAW on HSO 5, VSS on HSI 5, CID on HSI 6) | GTAS4 (FACT for 1GAA, sailorbob in [1GAA] §3); 1GAB, BABY UNKNOWN | UNKNOWN. ANTI and VET1 share a layout (SAW on HSO 8, the same decode at nearby addresses, `VET1.md`), and ANTI is the only European native-EDIS image held | `tools/align.py` of the BOA listing against ANY1, ANTI and VET1: the share of instructions in aligned runs says which family it is, as FACT |
| Engine | Explorer/Ranger 4.0 (stub ledger `[application.all]`, FACT), Cologne OHV V6 (INFERENCE, general knowledge) | Cosworth 2.9 DOHC 24V, a Cologne-derived V6, 195 PS ([WP-V6], FACT) | same block family, different heads and size (INFERENCE) | nothing; this is vehicle data |
| Cylinders and PIPs | 6, PIPsC [0xD71F] = 6, 3 PIPs per revolution | six cylinders, EDIS-6 ([1GAA] §2, [WP-EDIS]) | same (FACT both) | the PIPsC byte |
| Firing order | not in the ROM (EDIS module side) | 1-4-2-5-3-6 INFERENCE, weak source ([EDIS] sources report) | same if both are Cologne order (INFERENCE) | nothing; needs the engine |
| Ignition selection | type byte [0xD712] = 4, SAW when ≥ 4 | EDIS-6 (FACT); the selector kind UNKNOWN | UNKNOWN | the selector byte or its absence, and the poke runs of ANY1.md §1 |
| SAW | HSO 5, 1540 − 25.6 µs per degree, 10° (1284 µs) while cranking, multi-spark off | UNKNOWN ([EDIS] item 12: "whether 1GAA/BABY send the multi-spark code ... need the J3 dump") | every native strategy in the corpus shares the encoding (FACT, `README.md` §1.4), so a BOA one very likely does too (INFERENCE) | HSO channel, multi-spark flag and RPM window |
| IDM | HSI 7: 511 µs per firing, diagnostic widths 1536, 768, 1025 µs, a 130 ± 127 µs KOEO heartbeat ([0xD7CC], [0xD7D2]); without it KOEO 226 | UNKNOWN ([EDIS] items 8 and 12) | ANY1 is the corpus's only fully decoded IDM table, the best hypothesis for the module's codes (INFERENCE) | the IDM width table and heartbeat; [EDIS] §10 item 8 then needs only the scope |
| Air metering | MAF on ad6, curve 0xC02A (four members share one curve) | MAF INFERENCE, weak (forum report that a BOB runs on a BOA loom with the BOA MAF); [1GAA] §6 says UNKNOWN | ANY1, if BOA is MAF | the A/D scan table and the Vmaf code shape |
| Barometer | inferred from load at WOT ([0xC2FA] = 0), Bp in KAM | UNKNOWN | UNKNOWN | the BP switch byte or the HSI 2 handler |
| Injection | bank fire: HSO 6 and 7, one per bank, once per revolution | UNKNOWN ([1GAA] §6: "sequential vs bank-fire UNKNOWN"; no source found 2026-11-21) | VET1 if BOA is sequential (VET1 has six sequential channels, ch0-5, FACT `ignition-by-strategy.md`); ANY1 if bank fire | the injector HSO channels: the largest single change to the E4 profile |
| Gearbox | 0xD71E = 2 on KIP0, LAG0, M3Y, RAT1: converter clutch on HSO 1 and 3-4 shift solenoid on LSO 4, brake input on 0x0930.4; 0 on ANY1, GUM0, HAG0, NAP2 | automatic only, "improved A4LDe automatic gearbox with partial electronic shift control" ([WP-V6], FACT) | **ANY1's automatic members**, not ANY1.bin itself: their TCC and 3-4 solenoid are the A4LD's electronic controls (INFERENCE, general knowledge of the A4LD) | the gearbox switch and its outputs |
| Exhaust oxygen | two HEGOs, ad11 (bank 1, HSO 6) and ad4 (bank 2, HSO 7), closed loop after the timers [0xC4EC] | UNKNOWN; 1991-93 covers catalyst and non-catalyst markets ([1GAA] §6) | UNKNOWN | the A/D scan table and the closed-loop chain |
| Thermactor | AM1 LSO 0, AM2 port 0x092F.4, no OCC test on any member | UNKNOWN (INFERENCE: European cars of the period had none) | UNKNOWN | the AM code and OCC script |
| Self-test | 3-digit codes, fast block in second-third-first digit order, KOEO/KOER as ANY1.md §9.4, CM table 0x231A | EEC-IV self-test (INFERENCE [BABY] §6); 2- or 3-digit UNKNOWN | UNKNOWN | the code tables (inline BCD after the code calls) |
| PATS | none found (stub: UNKNOWN) | none on 1GAA and BABY cars ([RR], FACT for those cars) | same (INFERENCE) | the VID block |

## 3. What this means for the E4 profile

1. ANY1 is close to the BOA on the parts E4 is about: a six-cylinder EDIS-6 V6 with 3 PIPs per
   revolution, the shared SAW encoding, 10° cranking, MAF (if BOA is MAF), and an automatic
   A4LD-family gearbox on four members (INFERENCE overall; each part as labelled above).
2. For a BOA-like profile the nearer images are the **automatic** members. LAG0, M3Y and RAT1 share
   one MAF curve and one set of normalisers (ANY1.md §9.7, FACT); KIP0 has its own. The draft
   ledger's reference image is ANY1.bin (a manual), and its RPM and Load axes are wrong for the
   automatic members (ANY1.md §9.7), so a BOA stand-in should use a LAG0-referenced definition
   once the format allows per-member axes (INFERENCE).
3. Where ANY1 is likely not the nearer match: injection if the BOA is sequential (VET1), and code
   layout if GTAS4 is a European family like ANTI and VET1 (UNKNOWN either way).
4. BOB is outside EEC-IV (§1); for it ANY1 serves only as the engine and EDIS-6 model.

## 4. The J3 dump checklist

With one BOA image (any of 1GAA, 1GAB, BABY; [CMP] §6), the tools in `tools/` answer every
UNKNOWN in §2 that the ROM decides, the same way ANY1's were:

1. `identity_groups` key and `code.sig`; image size, checksum (identity and module).
2. Walk the listing; `align.py` against ANY1, ANTI and VET1 (strategy family).
3. Selector byte and poke runs; PIPsC; SAW channel, multi-spark flag (ignition).
4. A/D scan table, MAF code, BP switch, EGO channels (sensors).
5. Injector HSO channels and their pulse pattern in a running run (injection).
6. Gearbox switch and outputs (gearbox).
7. IDM width table and KOEO heartbeat; STO/STI pins; code tables; a KOEO bench run (self-test).
8. A `ledger-draft.toml` beside ANY1's, checked by `check_drafts.py`.

The scope items of [EDIS] §10 stay: the dump says what the ROM expects, not what the module does.
