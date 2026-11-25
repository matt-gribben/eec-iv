# PYAF2 (2L2AAC_PYAF246, 2002 Explorer Sport Trac 4.0 SOHC): V5-R items 1-3 and the V2-R oracle rows

Image `research/09-calibrations/PYAF2/roms/2L2AAC_PYAF246.256k.bin` (on `main` since 0bfce5a; not on the
`eecv-research` branch). 256 KB, banks [0, 1, 8, 9], code in 0, 8, 9, calibration in bank 1. Static only:
linear listings from the prebuilt `eec-dis` (`tools/lst/pyaf{0,8,9}.txt`), byte reads and `python3 -I`
scripts in `tools/` (`pyaf_dtc.py`, `findset.py`; under `emulator/docs/plans/evidence/eec-v/research/v5r/`; the listings `tools/lst/` are not kept, regenerate them with `eec-dis`). Nothing was run. Claim table: `PYAF2.tsv` (ids
`PYAF2-v5-n`). Oracle rows: `oracle.tsv` (family PYAF2).

The V4-R pass ([`PYAF2-v4r.md`](./PYAF2-v4r.md), ids `PYAF2-v4-n`; its TSV was written later in that run) traced
the channels, A/D, DUCE/HLOS and the PATS link. This note re-derives the rows the oracle and V5-R need, cites
v4r for the rest, and traces what v4r left open for V5-R: the immobilised flag and the spark command chain.

PYAF2 is not RUTH's code: it has RZASA's interrupt design (bank-0 handlers, the one-NOP window for p31-34) and
RZASA's direct-transceiver PATS, with a different RAM layout. RUTH's addresses do not carry over.

## 1. V2-R: interrupts (oracle input)

| Item | PYAF2 | Label | Claim |
|---|---|---|---|
| Vectors | all four banks resolve to the same handlers: p0-7 0:4FA4, 4FAA, 4FB1, 4FB8, 4FBF, 4FC6, 4FCD, 4FD4; p17 0:6476; p18 0:2409; p30 0:251D; p31-34 0:246A, 0:2485, 0:24A0, 0:24BB; p39 0:24D6; every other priority the default stub 1:D51A | FACT | PYAF2-v5-01 |
| Masks | HSI 0x0C = 0xC1, plus 0x50 when 1:5C02 != 0 (00), plus 0x02 always (`8:23A7 cmpb R0,1` is never equal); 0x1A = 0; I/O 0x08 = 0x04, 0x06 when Rc6 bit 4; HSO 0x12 = 0x00FF; 0x16 = 0x8040 (8:239A-23CB) | FACT | PYAF2-v5-02 |
| p17 | gated: the handler returns unless Rc6 bit 4 (0:6478) | FACT | PYAF2-v5-02 |
| p18 | 0:2409: jnb B2,Ra back to the return path, else pushes 0x2FF8 and reads the FIFO | FACT | PYAF2-v5-03 |
| p30 (tick) | 0:251D waits for HSO room, re-arms 0x96 at timer + [Rea+56] = 1:B31E = 250 ticks (0:2524-2529); watchdog `djnz R96` then `incb R5` (0:252C, 0:2545); every entry reaches `incb R93` (0:25C9) on a straight path | FACT | PYAF2-v5-04 |
| Loopback (H1) | ticks with R93 bit 1 clear: LSO A = [1:9954 + col] = 0xE4 until LSI A = [1:9956 + col] = 0x64 (0:25E3-2603; col = [Rf0+2] >> 1) | FACT | PYAF2-v5-05 |
| p39 | handler 0:24D6; re-arm 0x9F at timer + [Rea+9E] = 1:B366 = 2000 ticks (0:2512-2518) | FACT | PYAF2-v5-06 |
| p31-34 | the dispatcher loads R95 = 0x87C0, writes 0x16 = R95 under DI, `ei; nop; di`, then 0x16 = 0x8040 (8:2453-2465): p31-34 can be taken only on the NOP at 8:2463 (GW H10) | FACT | PYAF2-v5-07 |
| Software HSO commands with interrupt | 0x96 (tick), 0x9F (p39), 0x97 (0:3C4D), 0x99 (0:28EF, 9:7395), 0x9A (0:972F, 0:A76D): p31, p33 and p34 are armed by code; whether each is reached in a plain run was not traced | FACT (sites) | PYAF2-v5-07 |
| Tick-table / crystal | the tick table is picked by 1:251A = 06, a clock-rate selector (it equals the cylinder count only in value, PYAF2-rv-1); 250 ticks with 24 MHz constants (v4r). Crystal UNKNOWN (host), 24 MHz INFERENCE | INFERENCE | PYAF2-v5-04, PYAF2-rv-1 |

The §f.2 row for PYAF2 (assertions in `oracle.tsv`):

| Must be taken with no stimulus | Must be taken with a stimulus | Must never be taken | p30 observable (FACT) | HSI-side observable |
|---|---|---|---|---|
| p30 every 250 ticks plus latency; p39 every 2000 ticks plus the handler time to 0:2512 (all paths of 0:24D6 reach it) | p18 with H7; p0-5 with injector commands carrying the interrupt bit (INFERENCE); p17 only with Rc6 bit 4 | every `d` priority (8-16, 19-29, 35-38); p31-34 outside the window | byte R93 +1 per entry (0:25C9) | execution at 0:2409 |

## 2. V5-R item 1: PATS

| Item | PYAF2 | Label | Claim |
|---|---|---|---|
| Switch | no calibration switch found (as RZASA, "always on") | INFERENCE (search of the PATS code below) | PYAF2-v5-09 |
| Fault records | B2431 0x0A1A (0:B0C4), B1342 0x0A18 (0:B0E4), B1213 0x0A16 (0:B0F8), B1600 0x0A10 (0:B113), B1601 0x0A14 (0:B11D), B1602 0x0A12 (0:B127), B2103 0x0A0C (9:D7EE), all through the record helper 0:DEB0 with the record address inline; codes from 1:955C + (record - 0x900) | FACT (`tools/pyaf_dtc.py`) | PYAF2-v5-10 |
| State | the decision code 0:B09B-0:B13C keeps its state in data-bank-1 RAM: [0xF37B] bit 4 gates the routine, words [0xF398]/[0xF39A] carry the status bits tested before each record, [0xF35C] (compared with 6 and 0x50) picks B1600/B1601/B1602, [0xF35D], and the verdict byte [0xF392] (0x11-0x14, or 0 when [0xF39A] bit 2) | FACT (sites) | PYAF2-v5-11 |
| Link | bit-banged transceiver: TX on HSO 0x2A/0x0A (expander pin A, 0:2151, 0:2237, 0:23A9, 0:23FA), RX on 0x0C8C bit 1 (v4r) | FACT (v4r, HSO sites re-read here) | PYAF2-v5-12 |
| Immobilised flag | **not found.** RZASA's helpers (SET `pushp; ldb r,[base+90]; orb r,80; stb`, CLEAR with `an2b r,7f`) do not occur in PYAF2 (`tools/findset.py` finds MPON's 1:B817/1:B82C and no PYAF2 SET); 0x1510 in PYAF2 is a ring-buffer index in the A/D path (0:2F4C-2FEF), not a PATS flag. The trace stopped at the readers of [0xF392] | open | PYAF2-v5-13 |
| Route | (b) and (c) cannot be named until the flag and the injector-side gate are found; with no calibration switch, (c) has no patch byte | INFERENCE | PYAF2-v5-13 |
| KAM | not traced for PYAF2 (the PATS state is in data-bank-1 RAM 0xF35C-0xF39A, so D8's data-bank-1 RAM model must keep it, as RZASA's 0xF443-0xF445) | INFERENCE | PYAF2-v5-11 |

## 3. V5-R item 2: the spark command chain

FACT chain, INFERENCE meaning:

1. 9:AD35-AD54: [0xF2FE] = 2D lookup of **table 1:4038** (10 columns, through 8:2A0F) at the indices
   [0xF300] / [0xF302]; 9:AD59-AD78: [0xF2FC] = the same lookup of **table 1:3FE8**.
2. 0:3A63-3A90: [0xF2E6] (candidate) = [0xF2FE] x R5F x 2 >> 16 and [0xF2E8] = [0xF2FC] x R5F x 2 >> 16,
   both saturated; R5F is the PIP period by INFERENCE (it scales both words into ticks). With [Rf8+4B] = 0
   [0xF2E6] is limited by a dwell bound ([0xF2E4] >> 2 + 0x1C + [0xF2F7]) (0:3A98-3AC8); stored at 0:3ACB.
3. 0:36F5-377F: on time = [0xF2E6] + word [R66+90] (0x0210, the last PIP edge time by INFERENCE), or now + 4
   if already past; HSO **0x29** (set pin 9) in slot 0x15 at that time and **0x09** (clear) in slot 0x17 at
   on time + [0xF2E8]; expander pin A (0x2A/0x0A) instead when [Rfa+690] = 1:5A44 = 0x0A (it is 06). Neither
   command carries the interrupt bit.
4. After each pulse, when R61 bit 1, an expander message (LSO A 0xF0, D 0x0C, C [0xF30D], B [0xF30E], then A
   0x70) (v4r).

So PYAF2's commanded value is a **delay from the PIP edge** as a fraction of the PIP period ([0xF2FE], from table
1:4038), not an advance word in degrees; the advance is 1:4038's complement against the PIP-to-TDC angle, which
the code does not state (INFERENCE). Indices [0xF300]/[0xF302] were not traced.

## 4. V5-R item 3: channels, crank input, ignition kind, cylinders (from v4r, checked where marked)

| Item | Value | Label |
|---|---|---|
| Cylinders | 6 (1:5A44 = 06 and the six-entry firing table; 1:251A = 06 is the clock-rate selector, a table index at 8:2297, 8:2D5C, 9:AB11, not a loop count: PYAF2-rv-1) | FACT (bytes re-read) |
| Firing order, groups | 1-4-2-5-3-6 (1:2521, repeated); group byte of cylinder c at 1:252F + c (0:5062 `[R48+17]` with R48 = Rf4 + c): 1:2530-2535 = 00 00 00 02 02 02. v4r wrote "1:252F = 00 00 00 02 02 02", one byte early (1:252F is 00, the cylinder-0 slot) | FACT (bytes re-read; corrects v4r) |
| Injectors | HSO0-5, channel = cylinder - 1; open 0x20 + n (0:51D6), close n in slot 2n (0:5205) | FACT (re-read) |
| Crank input | HSI0 PIP to 0:3501, HSI6 CMP/CID to 0:302B, HSI7 to 1:D2CF (v4r) | FACT dispatch, INFERENCE names |
| Ignition | one pulse per event on HSO9 plus a per-pulse expander message; coil-primary records P0350/P0351 with set sites: integrated (module drives the coils) by v4r | INFERENCE |
| `[plant.ignition]` | no E4 output kind fits: not `saw` (no SAW width code) and not `spout` (the pulse is timed from the PIP edge by a delay table) | INFERENCE |

## 5. What V5a would need to switch PYAF2 on

PYAF2 is not a V5 target. If it ever is, it needs: the HSO9 spark kind (a timed pulse, not SAW or SPOUT),
data-bank-1 RAM (spark words 0xF2E4-0xF30E, PATS 0xF35C-0xF39A, A/D 0xF23C), the expander converter replies
(v4r), the one-NOP window (H10), and the immobilised flag (open).

## 6. Only by running (after V2-V4)

1. Whether p31, p33 and p34 are armed in a plain run (commands 0x97, 0x99, 0x9A exist; reach not traced).
2. The PATS verdict sequence with no transceiver answer ([0xF392] values over time).
3. Which of p0-7 are raised (which injector commands carry the interrupt bit).

## Plan deltas

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| §1.3, V2-R, V2h | 51 banked images, V2-R's six groups | add PYAF2 (one image, its own family): oracle rows in `oracle.tsv`, the 8065 verdict in V2h | PYAF2-v5-01 to -07 |
| D8, V2a | data-bank-1 RAM for RZASA | also PYAF2 (spark, PATS and A/D words at 0xF23C-0xF39A) | PYAF2-v5-11, -14 |
| E4 `[plant.ignition]`, V4c | `output` is `spout`, `saw` (or `coil`) | PYAF2 needs a delay-from-PIP pulse kind with a separate on-time if it is ever a target; until then, no `engine` capability for PYAF2 | PYAF2-v5-14, -15 |
| V4-R item 5, V4d | each family's immobilised flag | PYAF2's flag is still open; lead: readers of [0xF392] and the injector gate before 0:51D6 | PYAF2-v5-13 |
