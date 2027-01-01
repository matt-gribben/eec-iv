# BWAK3N2 X5: which oxygen sample reaches each report

**FACT:** On the compact stock image with the supplied bench startup, the front reports use a signed sample saved by the fixed-rate path. Rear samples are converted directly in the background pass. All four report bytes are written before that pass refreshes the processed words, so the latest raw conversion is not necessarily the value being reported.

## Verified channel map

Addresses are hexadecimal. Bank names below mean logical sensor banks, not verified cylinders or connector pins. Each row follows the same channel through the active conversion path.

| External command | Position | Descriptor | Raw word | Fixed signed / adjusted | Background signed / processed | Report byte |
|---|---|---|---|---|---|---|
| 2 | Front 1 | 1:987F | 0390 | 0634 / 0638 | 03A0 / 0392 | 1:F303 |
| 3 | Front 2 | 1:9882 | 0398 | 0636 / 063A | 03A2 / 039A | 1:F309 |
| 4 | Rear 1 | 1:986C | 0394 | Not used | 03A4 / 0396 | 1:F311 |
| 5 | Rear 2 | 1:986F | 039C | Not used | 03A6 / 039E | 1:F313 |

**FACT:** At 8:2692 the returned tag matched the expected tag before 8:269F wrote the response word. Single-channel magnitude and sign changes separated all four destinations. Opposite-valued pairs exchanged in both directions also followed the map. These are external converter words, not direct ADC channel numbers.

- **Signed conversion:** The exercised front and rear entries converge at 9:EC59. Clear bit 5, multiply the remaining unsigned word by 0x1AB1, shift right 18 bits, then negate if the original bit 5 was set. Raw 0x4000 and 0x4020 gave +427 and −427; both 0x8000 and the negative test 0x8020 demonstrate that bit 15 is not the sign flag.
- **Front:** Fixed processing visits logical banks 1 then 2, reading at 9:FB2C and storing at 9:FB43 and 9:FB48. Background processing visits banks 2 then 1. Although 9:DB3D loads a raw word, 9:DB42 takes the signed cache as the source. Stores at 9:DB47 and 9:DB5E wrote the same signed value on either side of the switchpoint call. The processed result at 9:DB63 is recomputed, not copied from 0638/063A. Both paths add the reference and subtract a bank switchpoint before flooring at zero. The two terms were both 461 here, not proof they always cancel.
- **Rear:** For banks 1 and 2 respectively, 9:DAF6 and 9:DB1C save the signed result; 9:DB01 and 9:DB27 save the nonnegative result. At 0:B819 the downstream reader saw the refreshed pair before the next report. This does not establish an active catalyst diagnostic.
- **Reporting:** At 9:D938, 9:D949, 9:D954 and 9:D967, the observed report is the high word of the processed value times 0x3200, capped at 255. A 0x4000 control gave 83, 0x8000 gave 166, 0x4020 gave zero, and 0xFFC0 demonstrated saturation. The report is a RAM byte, not an observed response on a vehicle network.

## Phase and competing writes

**FACT:** Sixteen main trials used the same startup and the same fourth subsequent 8:2654 stop. Four independent watchpoint repeats matched every predicted store in the selected windows, 106 per repeat. No additional writer to those sample or report locations appeared. The fixed pair ran seven times and the background pass four times per ordinary window.

| Change boundary | First changed front report | First changed rear report |
|---|---|---|
| Sixth 8:2654, before the rear list | Third | Second |
| Immediately after that channel's first subsequent store, at 8:26A2 | Second after change, third from common boundary | Third after change, third from common boundary |

Count each entry to 9:D91B once. In the first case, the rear words refresh after report one. Front acquisition follows the first background refresh and precedes the second, so the new front result is not published until report three. A late rear change misses the current conversion. A late front change starts after report one, but a second fixed acquisition still precedes report two. The smaller relative count is not a faster path.

**FACT:** Bit 1 of 1526 was clear at all 412 checks at 0:3836. The 64 observed queue checks at 8:F852 found equal zero offsets. There were no captured enqueue or dequeue operations and no watched queue writes. The queue did not supply these samples.

## Interpretation and limits

**INFERENCE:** CRAI8 pp. 1284, 1292–1294 and 1296 support the sensor names and the distinction between signed, adjusted and report values. Pages 1298–1300 discuss the transfer and sign convention; pp. 1333–1334 distinguish background and fixed processing. The ordering and arithmetic here come from BWAK3N2, not assumed source order. The reporting scale is consistent with 1024 sample units per volt; physical voltage accuracy was not tested.

**FACT, static comparison only:** CRAJ0 uses a helper at 0:BDE7 called from 0:9CF4 to read the signed pair saved at 0:BE18. ODAL1FA loads its pair inline at 0:A3BC after the fixed store at 0:C41A. Both have separate rear signed and nonnegative stores (CRAJ0 0:9CAE/9CB8, ODAL1FA 0:A375/A37F for rear 1). These are parallel code patterns, not transferable addresses or timing measurements.

**UNKNOWN:** Queue behavior in other operating states, nonzero learned offsets, exact sensor wiring, absolute hardware latency and diagnostic completion remain unverified. This is a stock-image input study, not a test of a different engine or calibration.

The companion x5-oxygen.dir adds 23 PC symbols to the X4 set. SAD 4.0.14.3 preserved all 65,375 ordered rows and 21,361 checked control rows without new diagnostics.
