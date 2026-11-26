# FTE1 (CDAN4-1ade4466): the HO2S input network (upstream ext 2/3, downstream ext 4/5)

Research pass with runs, 2026-11-26, branch `eecv-v4`. Labels: FACT = code bytes or a run; INFERENCE =
reasoned; UNKNOWN = not found. Addresses are `bank:addr`; image `roms/FTE1.BIN` (sha256 8012...9082).
Base registers as fte1-engine-profile.md §7 (Rf4 = 1:25A4, Rfe = 1:56DE, Rd8 = 0x0480, Rdc = 0x0880).
No source or ledger was edited; the runs used a scratch copy of the ledger and a throwaway test (deleted).
Follows fte1-extra-inputs-v4r.md §3 and closes its open item "HEGO polarity and why the fuel loop sits at
lambda 0.92".

## Summary

- The converter word is **upright, zero at 0, 39285 word counts per volt** (613.8 ten-bit counts per volt,
  full scale 1.667 V), and **bit 5 (0x0020) is a sign bit**: the word is a 10-bit magnitude x 64 with bits
  0-4 unused. The plant must write a **multiple of 64**.
- The plant cannot express that today: `PlantInputs::ego_counts_for` writes zero + gain x volts rounded to
  1, so bit 5 is arbitrary and half the samples read negative. One generic option is needed (§4).
- With the word rounded to 64, the unmodified ROM closes its loop at lambda 0.996 (2000 rpm, 15 %), P1000
  only over 300 s; with the downstream sensors added, lambda 0.993 and no P0136/P0156/P0172/P0175 (§5).

## 1. The conversion (FACT, code)

| Step | Where | What |
|---|---|---|
| Scale | 1:D903-1:D91A | `R44 = R28 & 0xFFDF; R44:R46 = R44 x 0x1AB1; shrdw 2; result = high word` = (word & ~0x0020) x 6833 >> 18. Then `jnb B5,R28` / `negw`: **bit 5 of the raw word set = negate**. Bits 0-4 are multiplied in (under 1 unit) |
| Upstream | 1:D5E6-1:D61F, loop over the banks | word [0x01A8] / [0x01B0] -> 1:D8FE (-> 1:D903) -> signed value 0x01B8 / 0x01BA. 1:D8FB (1:D8D7) writes the switch point [Rf4+F4] = 1:2698 = **0x01CD** to 0x15CC / 0x15CE; R34 = value + 0x01CD - [0x15CC], floored at 0 -> 0x01AA / 0x01B2 |
| Switch | 1:D638-1:D67F | `cmpw R34,R44` with R44 = [Rf4+F4]; above it sets **bit 7 of 0x00CD / 0x00CE (rich)**, a change sets bit 6 (switched) and counts 0x1080+bank, 0x107F, 0x1082+bank |
| Loop | 8:58F0-8:5901 | step direction bytes 0x0554 / 0x0555 from bit 7 of 0x00CD / 0x00CE; LAMBSE words 0x1322 / 0x1324 (0x8000 = 1) written at 8:58E5; the source code per bank at 0x13E6 / 0x13E7 (8:563B) |
| Downstream | 1:D5AD-1:D5E3 | word [0x01AC] / [0x01B4] -> 1:D903 -> signed 0x01BC / 0x01BE, floored at 0 -> 0x01AE / 0x01B6. Both are compiled in (`ad3b R2d,R0,2`, `ldb R2c,2`) |
| Rear trim | 8:53AD, 8:5407, 8:58A1 | LAMBSE centre = (0x2000 + [0x049A + 2 x bank]) x 4 (INFERENCE: the name; the run shows 0x049A moving only with ext 4/5 fed) |

Scale of the value (INFERENCE, strong): 1024 per volt. The constants on it are round volts: 0x01CD = 0.450 V
(switch point), 0x019A = 0.400 V and 0x0200 = 0.500 V (downstream monitor), 0x0600 = 1.500 V (over-voltage).
So word = volts x 1024 x 2^18 / 6833 = **39285 per volt**; a 10-bit reading of 1023 is 1.667 V.

Rich is high (FACT, code and run): above 0x01CD sets bit 7 = rich; the run with the same scale inverted runs
away (§5, run I).

Range and fault checks on the value (FACT, code):

| Check | Where | Bound |
|---|---|---|
| Over-voltage | 1:E7ED-1:E856, callers 1:EA25-1:EA56 (0x01AA, 0x01B2) and 1:F03A, 1:F068 (0x01AE, 0x01B6); records from table 1:630C | value above **0x0600** (word above 0xE62F, 1.5 V) -> P0132 / P0152 / P0138 / P0158 |
| Negative voltage | 1:D6B3-1:D712 | value below 0 adds [Rfe+7D+bank] to counter 0x15E2+bank; at [Rfe+7B+bank] it sets bit 1 of 0x042C+bank, which selects record 0x097A / 0x098C (P0130 / P0150) at 1:DBAC-1:DBB5. **Calibrated off**: the increments 1:575B, 1:575C = 00, the limits 1:5759, 1:575A = FF |
| Activity | 1:DA66-1:DC41 | three timers per bank (0x0341-0x0346, limits [Rfe+A6..B1]) on switching, stuck lean, stuck rich: P1130 / P1131 / P1132 (records 0x09BA + 2k), P1150-P1152 (0x09C0 + 2k), P0131 / P0151 (0x097C, 0x098E). No test of the word itself |
| Downstream monitor | fte1-extra-inputs-v4r.md §3 | minimum at most 0x019A and maximum at least 0x0200, else P0136 / P0156 |

So the valid word range is 0x0000..0xE600 with bit 5 clear (FACT); nothing bounds it from below.

## 2. What the module expects from a sensor

| Sensor | Word (x 64) | 10-bit reading | Value | Reads as |
|---|---|---|---|---|
| 0.05 V (lean) | 0x07C0 | 31 | 0x0033 | lean |
| 0.45 V | 0x4500 | 276 | 0x01CC | at the switch point 0x01CD (277 counts = 0x01CE is the first reading above it) |
| 0.85 V (rich) | 0x8280 | 522 | 0x0366 | rich |
| 1.50 V | 0xE600 | 920 | 0x05FE | just under the over-voltage limit 0x0600 |

FACT (arithmetic on 1:D903; the first three seen in run Q: 0x01A8 = 0x07C0..0x76C0, 0x01B8 = 0x0033..0x0318).

Why bit 5 (INFERENCE): the converter returns a 10-bit magnitude in bits 15-6 and a polarity flag in bit 5
(a sensor below its signal return). Other converter limits in this strategy are multiples of 64 or 128
(MAF 0x12C0, purge flow 0x0780 / 0xFC80), which agrees with a 10-bit result x 64.

## 3. Proposed `[plant.inputs]` for FTE1

| Key | Value | Label | Source |
|---|---|---|---|
| `ego_inverted` | `false` | FACT | 1:D638-1:D652 (above the switch point = rich); runs Q and I |
| `ego_counts_per_volt` | `39285` | INFERENCE (strong) | 1:D903 scale (FACT) with the value read as 1024 per volt from 0x01CD, 0x019A, 0x0200, 0x0600 |
| `ego_zero_counts` | `1` (0 is the traced zero) | FACT for 0 | 1:D903 has no offset. The ledger loader refuses 0 ("v is a positive number"), so 1 stands in; rounded to 64 it is 0 |
| word step (new option, §4) | `64` | FACT (need), INFERENCE (10-bit converter) | 1:D907, 1:D914; runs N and Q |
| `signal.ego3`, `signal.ego4` | `ext:4`, `ext:5`, in `driven_ad` | FACT | 1:D5B5, 1:D5D4 |
| `ego_post_tau_s` | `2.0` (10.0 also ran) | INFERENCE | plant model; runs P2, P10 |

## 4. The plant option needed (not implemented)

`PlantInputs::ego_counts_for` (`emulator/src/ledger.rs`), `AnalogIn::Ext` arm: the word must be rounded to the
converter's resolution. A generic `[plant.inputs]` key, for example `ego_word_step = 64` (default 1 = today's
behaviour): `word = round(c / step) x step`, clamped to `0..=65535 - (65535 mod step)`. It applies to ego1-ego4
on converter channels. Allowing `ego_zero_counts = 0` would let the ledger state the traced zero.
An AND mask (`ego_word_mask = 0xFFC0`) would also work; the step says what the hardware does.

## 5. Runs

Routine (as `on_the_dyno` in `emulator/tests/eec_v_plant.rs`): `ambient 20 / warmup 1 / engine-temp 88 /
hold 2000 / start / wait 3 / throttle 15 / wait 4`, then `Run` in 0.05 s steps, sampling `state.lambda_exh`
and RAM. Ledger: a copy of FTE1's with only the `[plant.inputs]` lines changed (and ego3/ego4 as the test
`downstream_sensors_follow_the_catalyst` adds them), loaded with `Registry::load_dir`. Codes: records
0x0900 + 2n with byte 0 & 0x2F, through table 1:5942 (p = pending, S = stored). Lambda is the mean over the
last 30 s, both banks alike unless shown.

| Run | Network | ROM / plant | Seconds | Lambda (range) | LAMBSE 0x1322 | Codes |
|---|---|---|---|---|---|---|
| B | committed (inverted, 65472, 13094) | as built | 62 | 0.923 (0.90..0.95) | 0x6795..0x6D99, rising | S P1000 |
| N | upright, 1, 39285 | as built (bit 5 arbitrary) | 187 | 0.48..0.70 | 0x599A (the rich limit) | p P1131, P1151 at 67 s; + p P0131, P0151 at 187 s; S P1000 |
| U | upright, 1, 39285 | ROM edit 1:D914 = `20 03` (sign test skipped) | 307 | **0.996** (0.964..1.023) | 0x7B04..0x8270 | S P1000 only |
| I | inverted, 34916, 39285 | same ROM edit | 127 | 0.484 | 0x599A after swinging to 0xA666 | p P1131, P1132, P1151, P1152; S P1000 |
| G | upright, gain 30000 / 50000 | same ROM edit | 127 | 0.987 / 1.003 | about 0x8000 | S P1000 only |
| **Q** | upright, 1, 39285 | **ROM as built; a scratch copy of the emulator with the word rounded to 64** | 307 | **0.997** (0.970..1.024) | 0x7B69..0x820B | **S P1000 only** |
| P2 | U + ego3/ego4, tau 2 s | ROM edit | 607 | 0.993 (0.974..1.016) | 0x7B1E..0x80F6 | S P1000 only |
| P10 | U + ego3/ego4, tau 10 s | ROM edit | 607 | 0.993 | 0x7AA2..0x80F2 | S P1000 only |
| **QP** | Q + ego3/ego4, tau 2 s | ROM as built, word rounded to 64 | 307 | **0.993** (0.973..1.021) | 0x7B03..0x8119 | **S P1000 only** |
| L | QP's ledger at 1200 rpm, 5 % | ROM edit | 307 | 0.996 (0.986..1.010) | 0x7B12..0x7F00 | S P1000 only |
| R | committed network + ego3/ego4, tau 2 s | as built | 277 | 1.02..1.08, wandering | 0x8152..0x90DA | p P0172, P0175 from 127 s; S P1000 |

All FACT (runs). Notes:
- Run B's 0.92 is not a closed loop: the committed network puts a rich sensor at 0xD44B..0xD4B3, which reads
  +/-0x0588 (1.38 V) by the chance of bit 5, so the strategy sees a sensor "switching" on noise.
- Closed loop in the strategy's own state (run U/Q): 0x13E6 / 0x13E7 go 04 -> 00 at about 27 s; bits 7 and 6
  of 0x00CD toggle (00..C0); the upstream value 0x01B8 swings 0x00CD..0x0318 (0.20..0.77 V).
- Run Q's scratch copy changed one line (`((c / 64).round() x 64)` in `ego_counts_for`); the repository's
  source is untouched. The ROM edit of runs U, P2, P10, L is equivalent within 1 value unit (bits 0-4).
- Downstream (QP): words 0x4F80..0x5BC0, values 0x0212..0x0264 (0.52..0.60 V); the rear trim 0x049A settles
  at 0xFFB6..0xFFCD (centre 0.991..0.994), against 0xFFEF without ext 4/5. The min/max latches 0x071E / 0x0720
  hold 0x0033 / 0x0282 (from the lean start and the first rich swing), inside the P0136 pass window. The
  monitor state 0x0456 stayed 00 for 600 s: **the downstream monitor did not run**, so P0136/P0156 staying
  away is not a pass of that monitor.
- Gain sensitivity (run G): the mean moves under 1 % for -24 % / +27 % gain, so the runs prove polarity and
  bit 5, not the gain; the gain rests on the thresholds (§1).

## 6. Found on the way (not HEGO)

- FACT (runs U, Q): in open loop (first 27 s, LAMBSE 0x7900..0x8000) the plant runs at lambda 1.23..1.26; on
  closing, LAMBSE drops to about 0x6200 and climbs back to 0x8000 over 60 s. INFERENCE: an adaptive term
  takes up about 25 %; the plant's fuel or air scale is that far from the strategy's at this point. No
  P0171/P0174 in 600 s.
- FACT (run at 3000 rpm, 30 %, also with the committed ledger): p P1747 and S P1270 within 37 s, lambda 1.7+
  (fuel cut). The held EPC monitor word 33255 is below the expected word there; not a HEGO effect.

## Open

- The gain is INFERENCE (1024 per volt from four round thresholds); a hardware source for the converter's
  1.667 V span and the sign bit was not looked for.
- The downstream monitor's entry conditions (state 0x0456) and the catalyst monitor (P0420/P0430) did not
  run; `ego_post_tau_s` is not constrained by these runs (2 s and 10 s both pass).
- The rear trim's limits (0x049A sits near 0xFFB6, possibly a clamp) and its target voltage were not traced.
- The 25 % open-loop lean offset and the adaptive cell that absorbs it; the EPC monitor at higher load.
- The closed-loop flag by name: 0x13E6 = 00 is used here as the sign (INFERENCE); source code 04 not decoded.
- LJC1 not checked.
