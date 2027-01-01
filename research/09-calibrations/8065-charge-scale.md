# Metered air, selected fill and background flow

The meter integral, the charge selected for an induction event and the
background copy are different signals. Use **the selected word** for
delivered fill in a strategy-driven simulation. It is the controller's
estimate, not a physical measurement. Do not use a reference charge, a
displacement calculation, or a meter sample in its place.

Run numbers use the [six separate exports and model clocks](8065-image-checks.md).
Addresses, status bytes and masks are hex. Other numbers are decimal. No
ledger, edits, vehicle, diagnostic requests or sensor captures were used.

## Reset and the background calculation

**FACT (I1 to I6).** From a fresh load watch the low byte of both words
for writes by the initialization site below, ignoring earlier clears.
After both writes the selected and saved words were each 2097. In I1 and
I2 to I5 the selected word was initialized first; in I6 the saved word
was first. Do not sample between them and call that an event.

| Run | Initializer | Selected to saved | Later copy | Speed N | Count C | Flow A and writer |
|---|---|---|---|---|---|---|
| I1, AOL3 | 8:21BE | 01A0 to 019E | 0:79B6 | 011C | 1:39FA = 8 | 134A at 0:7B45 |
| I2 to I5, BWAK3N2 | 8:21CB | 0156 to 0154 | 8:68E5 | 013E | 1:3D02 = 6 | 0138 at 8:6AA9 |
| I6, ODAL1FA | 8:21BE | 10BA to 10BC | 8:3537 | 0186 | 1:3A3C = 8 | 132E at 8:3738 |

**FACT (A1 to A6).** Call the saved word Q. All 216 observed flow
writes matched `floor(Q × C × N / 32768)`. No saturation was observed.
Check the firmware's intermediate arithmetic rather than fitting that
formula to the final word:

- **A1:** At 0:7B33 take C and Q. At 0:7B39 check the normalized product
  C × Q, then multiply its high word by N. At 0:7B40 the right shift
  count is one less than the normalization count.
- **A2 to A5:** At 8:6A94 take twice C and Q. At 8:6A97 the product
  2 × C × Q spans two words. At 8:6A9E check both partial products
  with N. Add the high half of the low product to the high product.
  At Q = 5703 the first product is 68436, so retaining only a 16-bit
  intermediate is wrong. With N = 6400 the stored result is 6683.
- **A6:** At 8:371E take C and N. This order is different from A1.
  At 8:3727 take the normalized high word of C × N and multiply it by
  Q. At 8:372D check the product and the decremented shift count.
  With N = 4800 and Q = 6059 the stored result is 7100.

**Reproduction.** Start each condition after 200000 instructions from
reset. Use the [HSI generators](../../emulator/bench/README.md#set_hsi_pulse)
on 0 and 6. For A1 and A6 set four pulses per revolution at 240, 1200
and 3000 rpm, with HSI6 high for seven periods and low for one. For
each of A2 to A5 use three pulses per revolution at 800, 1600 and 3200,
and five periods high, one low. Leave the converter at default. Collect
the first 12 sequences per condition at the three PCs above followed
by a two-byte watch on A, checking the actual writer. Use N at the
multiply, not four times the requested rpm. For example, at the 1600
setting all four BWAK runs first sampled 2133 then 6400. These are
synthetic waveforms, not evidence of real sensor phasing.

## From converter input to the meter integral

**FACT (M2 to M6).** The on-chip A/D and the external converter are
different. Use [set_ext](../../emulator/bench/README.md#set_ext) on
channel 1 with the default loopback expander. On separate loads use
0 as the control, then 16384, 24576 and 32768. These are raw diagnostic
stimuli, not a physical transfer table. Start M6 at 200000 instructions
with the A6 middle waveform. Start M2 through M5 at the first 8:6A74
after reset with the A2 middle waveform. Set the input before the waves.
Check the word in R4A and status E1 at 0:4DCA (M6) or 0:4C30 (M2 to
M5). Every R4A matched the requested converter word. This identifies a
simulated input route, not a harness pin or a voltage.

The following comparisons use the first six integral stores per load,
then the next diagnostic calculation. All 120 integral results matched,
including the startup intervals. All 20 diagnostic results agreed with
the register calculation and the subsequent memory view.

### ODAL1FA

**FACT (M6).** The meter word W goes to 1354 at 0:4E16. At 0:4E8A
take the previous and current readings in R4C and R50 and elapsed ticks
T in R48. The gain G at 07A6 was 256. For the observed range:

1. Normalize the sum of the two readings to a 32-bit value, retaining
   its high word. Multiply that word by T and normalize a second time,
   again retaining the high word. A zero operand stays zero.
2. Multiply by G. Right shift by the sum of the two normalization
   counts less 14. A count above 31 produced zero. Compare R4C just
   before 0:4EC0 and 0754 after the store.
3. At 8:398A take W. At 8:399D the result for 1114 is
   `floor(W × 45360 / 7636)`; 7636 is half the word at 1:AAFE,
   **not** the normalization divisor 7646 at 1:2DEA.

Example: at input 24576 both readings were 430. With T = 3516 the
integral was 2952. The diagnostic result was 2554.

### BWAK3N2

**FACT (M2 to M5).** Take U in R4E at 0:4C7F. The word at 1:B1F0
was 34359 in each image. Two separate roundings produce different
words:

- At 0:4C8A, 02F6 gets `floor((U + 1) / 2)`. This is the input at
  8:6CE7. The result before 8:6CF8 is `floor(02F6_value × 45360 / 8192)`
  for these samples. Compare the F2FC window after the store.
- At 0:4C94, 0128 gets `floor((U × 34359 + 32768) / 65536)`. This
  is W. At 0:4CFA take R48, the sum of two readings, and R52, the
  elapsed ticks T. G at 0826 was 256. In these non-overflowing samples,
  0:4D29 wrote `floor(floor(R48 × T / 4) × G / 65536)` to 1216.

At input 24576, U = 770. The diagnostic input was 385, the result
2131 and W was 404. The first interval was 17761 ticks for stock,
17100 for race B and 17114 for race run and the full export. By sample
six T was 3125 and the integral was 2465 in each. Do not extrapolate
from one boot interval.

## What the strategy actually selected

**FACT (V2 to V6).** Repeat M from reset but instead stop immediately
before each of the first 16 foreground publications. Check the flags,
the three sources, R48 and the completed word write. The selected source
agreed at all 320 writes.

- **V6:** [ODAL1FA](ODAL1FA-observations.md) at 0:50E1. At zero input
  the counts were four crank, twelve alternate, zero normal. At each
  nonzero input the counts were four, eight and four. On publication five
  at input 24576 the integral was 2952, current input 0304 was 2982
  and the selected 10BA was 4122. At input 32768 the same publication
  selected 5083.
- **V2 to V5:** [BWAK3N2](BWAK3N2-observations.md) at 0:4FE7. On all
  256 writes CA bit 7 selected 1214 = 5703. The integral changed, but
  neither 1216 nor the normal candidate was delivered. A simulation
  that substitutes the meter integral here hides a real state distinction.

## Mass scale and its limits

**INFERENCE, independently derived for M6 and M2 to M5.** The two
diagnostic paths are consistent with [Mode 01 PID 10](https://obd2pid.com/pids/01-10)
in hundredths of a gram per second. The common multiplier 45360
corresponds to a rounded 453.6 grams per pound. On that interpretation,
let K be working meter counts per pound/second and F be timer ticks
per second. Two readings averaged over T ticks represent
`(W_previous + W_current) × T / (2 × K × F)` pounds. In both observed
integrators the gain gives approximately `(W_previous + W_current) × T / 1024`
raw counts before truncation. Thus the implied counts per pound are
`K × F / 512`, **without using displacement or a reference charge**.

| Path | K from diagnostic and working words | F from the [clock checks](8065-image-checks.md#timer-consumers-and-nominal-rates) | Counts per pound |
|---|---:|---:|---:|
| M6 | 7636 | 281250 | 4194580.08 |
| M2 to M5 | 8192 × 2 × 34359 / 65536 = 8589.75 | 250000 | 4194213.87 |

Both estimates are within 0.007 percent of **4194304 (2^22)**.
The speed responses also support N in quarter rpm. At one induction
every two revolutions per cylinder, the observed background equation
then gives A in 1/1024 pound per minute if Q is Q22 pounds per event.
For a physical-unit display use `Q × 453.59237 / 4194304` grams
([NIST Handbook 44, Appendix B](https://www.nist.gov/system/files/documents/2025/12/30/appb-26-HB44-20251210.pdf)),
not the rounded diagnostic multiplier. Preserve the raw word and label
the unit conversion as inferred.

**UNKNOWN.** The diagnostic IDs were not verified over a scan link.
The model clocks, Q22 interpretation, physical airflow and actual
induction timing have not been verified on hardware. An independently
calibrated airflow measurement and a time-aligned measurement of event
rate would test this inference. No non-crank BWAK selection was seen.
AOL3 shares the background arithmetic but was not part of M or V;
its meter scale is not independently established here.
