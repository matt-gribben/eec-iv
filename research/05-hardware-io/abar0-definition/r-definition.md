# ABAR0 (EXIT) definition: the census and the draft

The tables and curves of EXIT's definition, merged into `research/09-calibrations/ABAR0/ledger.toml` (the draft file is not kept), for
`research/09-calibrations/ABAR0/ledger.toml`. Labels as in README.md. Scripts in `probes/` (`d*.jsonl`);
the generator that turned the runs into entries is described in section 4 so the draft can be rebuilt.

## 1. Method

1. **Census** (`probes/d1-census.jsonl`): `census` with plant `engine` on the conditions EXIT can run
   without a vehicle file: engine-crank, engine-idle, engine-part, engine-purge (240 s), engine-wot,
   engine-decel, engine-cold. engine-idle-gear and engine-drive need a vehicle (the strategy names none:
   "the engine runs in neutral only"), and self-test / engine-koer need a self-test profile, so they were
   left out. Result: **256 lookups read, 50 gated with an address, 3 gated with none**; the census TSV
   is `census.tsv`.
2. **Address rules** (FACT, the census's own verification): the inline base-word rule holds on every
   recorded call of the curve stubs 8:27AE (24 calls), 8:27B4 (4), 8:27B9 (2), 8:27BE (30), 8:2811 (13)
   and 8:2821 (62), no mismatch; base+constant on the table entries 8:2906 (3), 8:2918 (13) and the
   wrapper 8:514B (2). Every lookup is in data bank 1.
3. **One recorded drive** (`probes/d2-drive.jsonl`): a -7 °C start, warm idle, 240 s at 25 % throttle,
   wide open, a closed-throttle overrun and part throttle on the plant, then `axis` on every table the
   census read and `undefined` with details (points, cells, signs, call sites). It read 233 of the 256.
4. **Stubs and signs** (FACT, 8:27AE-8:27C5 and 8:2811-8:2821, the entry code; the run's signs agree):
   byte curves 8:27AE x signed, 8:27B4 both, 8:27B9 y signed, 8:27BE unsigned (Rec bit 5 = x signed,
   bit 4 = y signed); word curves 8:2811 x signed, 8:2817 both, 8:281C y signed, 8:2821 unsigned. Tables:
   8:2901 signed with 4.4 positions, 8:2906 unsigned 4.4, 8:2913 signed 8.8, 8:2918 unsigned 8.8
   (Re3 bit 7 = signed; 8:2906 shifts both positions by 4).
5. **Inputs** (FACT where the call carries them): each inline curve call holds its curve word and the
   input's address in the four bytes after it; the generator reads them from the image at every call
   site. The traced inputs: 0x010C rpm word (rpm x 4), 0x006A ECT byte and 0x006B ACT byte (2 °F a count,
   written at 8:32A2 and 8:30A4 after a filter; 97 and 42 at 90 °C and 29 °C in run d2), 0x01A4 load
   (8:43C9-8:43DA: air per intake over 1:24BC; 0x8000 = 1.0 INFERENCE), 0x0102 air charge rate (8:43B1-8:43C9),
   0x0837 barometric pressure (239 = 29.875 inHg x 8, INFERENCE), 0x0280 desired idle (16 rpm). The
   writers were found with watchpoints (`probes/d3-writers.jsonl`).

## 2. Results

| | entries | from the runs | from the image only |
|---|---|---|---|
| tables | 57 | 53 read (column counts as the lookups passed them) | 4 gated (columns from the call site) |
| curves | 247 (+ the three the ledger has) | 205 read (pairs as the lookup read them) | 42 gated (pairs read to the X-minimum pair) |
| axes | 114 | 14 with breakpoints from their normaliser | 100 index axes (input not traced) |

- **Rows of a table** (INFERENCE): the spacing to the next known structure when it is a whole number of
  rows within reach of the rows read (adjacent tables: 1:2C1C, 2C6C, 2CBC, 2D0C, 2D5C every 0x50 = 10 x 8;
  1:36DE, 3741 every 0x63 = 11 x 9; 1:38B3-1:390D every 30 = 6 x 5), else the rows read (a lower bound).
  Traced exceptions: 1:3550 has 6 rows (its row curve 1:33FE stops at Y 0x0500; the bytes after row 5
  are not duty cells), and 1:2FA8 is 2 x 2 (`ldzbw R38,2` at 8:4FAF; both its curves top out at 0x0100).
- **Gated tables, columns from the call site** (FACT): 1:3656, 1:3674, 1:3692 take 6 columns
  (`ldzbw R38,6` at 8:6F4B, 8:6F34, 8:6F62), 5 rows by the spacing; 1:2FA8 as above.
- **Gated with no address** (not in the draft): 8:5A0C and 8:5A22 look up two-column tables in RAM
  (R3c = 0x44 and 0x40, 8:5A08, 8:5A1E), not calibration; 1:A415 is the unsigned path of the spark lookup
  1:A41D (`rombank 8; call 2918` when Rdb bit 0 is set), whose table pointer the caller passes.
- **Verified**: with the draft in a scratch copy of the ledger the image matches it as a verified
  definition, a warm drive leaves `undefined` empty, and `reverify` passes all 310 checks (every curve's
  pairs as the lookup reads them, every table inside the image); `emulator/tests/exit_definition.rs` passes
  against that copy (`EXIT_LEDGER_DIR`).

## 3. Named entries

- **Base spark, 1:3850** (FACT for the role at the tested state): 11 x 9 signed bytes read at 1:A41D
  (8:2913). A poke of +16 counts on every cell (an experiment, `probes/d4-poke-3850.jsonl` against
  `d4-base.jsonl`) moved the fired advance from 12.97 to 20.94 degrees at a warm 2000 rpm dyno hold: 0.5
  degree a count. The same poke on 1:36DE and 1:3741, the other two 11 x 9 tables of that site, moved
  nothing there; what selects among the three is not traced. Row 0-1 cells 100 (50 degrees) falling to
  0-18 by row 8: load rows (INFERENCE, as FTE1's 1:3B6D). Its axes are not decoded (the positions arrive
  in registers).
- 1:29EC moved the advance by 1.1 degrees under the same poke (a spark term; its role is not traced).
- **Idle air duty, 1:3550** with its curves 1:341E (desired valve air 0x114C, 1/4096 lb/min INFERENCE)
  and 1:33FE (input 0x1190): README section 6.
- Normalisers the axis tool decoded are named by their input: rpm to column (1:2328, 1:2AAC, 1:5216),
  load to row (1:21B2, 1:21FA, 1:2B7C, 1:3E50, 1:51DE).
- Every other curve is named by its traced input ("Curve of RPM (1:21DE)") or by its address with the
  input's RAM in `x_name`; every other table by its address. Groups other than the named ones are a
  placeholder ("fuel"); scales and units are raw (1, ""), labelled INFERENCE in `field_labels`.

## 4. Not done, open

- The fuel tables (open-loop lambda, after-start, crank fuel) are not identified. At a warm 2000 rpm hold
  with 20 or 45 % throttle, and free at 25 %, the plant reported lambda 0 (no fuel burnt) and negative
  torque with 99 kPa MAP and 163 kg/h of air (`probes/d5-base45.jsonl`, `d5-free25.jsonl`): EXIT cuts or
  withholds fuel off idle on the plant, so poke probes of fuel tables there show nothing. For the parent
  (fuel / idle thread): this is likely the same cause as the high idle.
- 100 index axes: the row and column inputs of those tables arrive in registers; `axis` found no
  normaliser or an ambiguous one.
- engine-idle-gear, engine-drive, self-test and engine-koer were not censused (no vehicle file, no
  self-test profile); lookups only those reach are not in the draft.
- The generator (`tools/gather.py`, `tools/gen.py`, `tools/names.json`; paths inside are the session's and need editing to rerun): census rows + the session's `undefined` details + `axis`, names
  from a table of traced inputs; rebuilding needs only the two `d1`/`d2` runs.
