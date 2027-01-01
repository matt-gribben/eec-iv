# ODAL1FA X5: what the oxygen input task actually reads

**FACT:** In the stock startup experiment, the front inputs reached the background task through an earlier fixed-rate sample. The rear inputs were converted there from the current full scan. The separate monitor queue was visited but delivered no samples. A fresh reading at the raw address did not guarantee a fresh front value.

## Channel map

**FACT:** Addresses are hexadecimal. A and B denote software indices 0 and 1, not vehicle sides. Each trial used the same unmodified image and startup. Only external converter inputs 2 through 5 varied.

| External channel | Software path | Raw word | Fixed signed / adjusted | Background signed / nonnegative | Prior-value byte |
|---|---|---|---|---|---|
| 2 | Front A | 01A0 | F068 / F06C | 01B0 / 01A2 | 111B |
| 3 | Front B | 01A8 | F06A / F06E | 01B2 / 01AA | 1121 |
| 4 | Rear A | 01A4 | Not used here | 01B4 / 01A6 | 1127 |
| 5 | Rear B | 01AC | Not used here | 01B6 / 01AE | 1129 |

**FACT:** The full scan at 8:264D reaches descriptors at 1:937E and 1:9381 for 4 and 5, then 1:9390 and 1:9393 for 2 and 3. The separate 8:70BF call through 8:26D7 selects only the latter pair at 8:26E5. Both use 8:26B7 for reply-tag comparison and 8:26C4 for the indirect write. Thus the writer PC alone cannot identify the scan. Across ten background completions per run, ten full and fifteen short scans produced 25 writes per front word and ten per rear word.

**FACT:** The front entry at 0:B525 and rear entry at 0:B538 converge at 0:B539. Clear bit 5 of the raw word, multiply unsigned by 0x1AB1, discard the low 18 product bits, then negate the result if original bit 5 was set. The tested words 0x4000, 0x8000 and 0x4020 gave 427, 854 and −427 in internal units. The alternative 0:B52B calculation did not run.

## Sample order and competing writers

- **Front:** The fixed task visits A then B at 8:70DD and 8:70E8. It reads the raw word at 0:C403 and writes signed then adjusted values at 0:C41A and 0:C41F. The adjustment is the signed value plus the 1:27DE reference minus the corresponding 1558/155A word, with a floor of zero. Both terms were 461 here. Startup seeded the latter at 0:C02B; the alternative 0:C2CE writer did not run in the observation windows.
- **Background:** The rear loads at 0:A36F and 0:A392 feed signed stores at 0:A375 and 0:A398, then zero-floor stores at 0:A37F and 0:A3A2. Front B then A load raw at 0:A3B7, but take their signed value from F068/F06A at 0:A3BC. Stores at 0:A3C1 and 0:A3D8 bracket the adaptation call. The latter is the last signed writer, followed by the independently adjusted store at 0:A3DD.
- **Byte reporting:** Earlier in the same task, 0:A4F1 scales the preceding background nonnegative words by 0x3200, takes the high product word and caps it at 255. Stores at 0:A1C1, 0:A1D0, 0:A1D9 and 0:A1EA precede the next conversions. A 0xFFC0 input produced 1706 internally and a saturated report of 255 on the following visit. These are RAM bytes, not proof of an external diagnostic transmission.
- **Fixed state:** 0:C43C writes F070/F072 using the 8:2979 average with factor 0xB375. On the first seven of fifteen fixed visits, 0:C3E4 first reseeded both histories to 461. With R97 bit 4 set, 0:C471 skipped the bound-learning path. The front 0x8000 steps moved the selected F07C/F07D state from 0xFF to 1; rear-only steps did not. Bit 7 of 0432/0433 at 0:C533 marked a change, not a persistent level. These bytes also have other writers, including 0:C4F5 for bit 6 and 0:A4D5 for bit 1.

## Phase test

**FACT:** Fourteen independent runs ended at the tenth 0:A4E4 boundary after the supplied 200,000-instruction startup and generator setup. Before stimulation, five fixed pairs had staged zeros. With all four external words set to 0x4000, the first boundary showed 427 at both rear signed words but still zero at both front signed words; all four were 427 at the second. In eight single-channel trials, changing one word after boundary 4 affected only the matching signed result at boundary 5. A paired exchange of 0x2000 and 0x8020 produced 213 and −854 and reversed with the inputs.

| Change after boundary 4 | First new front background value | First new rear background value | First new report bytes, front / rear |
|---|---|---|---|
| Immediately after boundary 4 | 5 | 5 | 6 / 6 |
| After first short scan, before its conversion | 5, following another short scan | 5 | 6 / 6 |
| At 8:2679, just before full serial acquisition | 6 | 5 | 7 / 6 |
| At 8:26C9 after full acquisition | 6 | 6 | 7 / 7 |

**FACT:** In the 8:2679 case, the front raw words changed in block 5 but the front background words still held 427. The new rear pair was complete 7,765 model states after the change; new front staging completed after 282,522 and both front background values after 460,470. These are event-to-event differences in one model run, not specified hardware periods.

## Separate monitor queue

**FACT:** The producer at 0:31BB tested 042A bit 5 clear on all 57 visits per trial. It cleared both offsets at 0:31C2; 0:A96D also cleared them four times. Seven visits to 8:D594 found both 0434 and 0435 zero. Neither 0:A796 nor the queue write, read or signed transfer at 0:3240, 8:D5A4 and 8:D5D5 executed. The task-entry cursor and corresponding ROM words identify 1:A88E and 1:A8C8 for 8:D594 and 1:A88C, 1:A8AC, 1:A8C6 and 1:A8E6 for 8:70B9. The cursor can change during a scan, so scan classification used entry points and descriptor order.

**FACT, static only:** The other branch selects front channels by byte offset modulo four at 0:3203, stores a per-index copy at 0:323B and a word in the ring based at 0400 at 0:3240. Offsets advance by two modulo 32; 0:3255 commits the next write offset only if it differs from the read offset. The nonempty reader advances 0435 and can call 0:B525 before writing the separate 156C-based pair. This is not the F068 stage.

## Comparison and limits

- **FACT:** The matched CRAJ0 listing has a related bit-5 conversion at 0:AFF2 and 0:B002, a fixed store at 0:BE18 and a staged read at 0:BDE8 using 13B2. Its ring writer at 0:B9D3 advances the offset before checking equality, unlike ODAL1FA. BWAK3N2 has the related conversion at 9:EC59, a 0634 stage at 9:FB43 and 9:DB42, and distinct ring access at 0:38BB and 8:F861 based at 050C. These comparisons are static, not shared addresses or timing assumptions.
- **INFERENCE:** CRAI8 pp. 1294 and 1296 support the upstream/downstream interpretation, pp. 1299 to 1300 the sign convention, and p. 1333 the staged return despite a raw argument. Pages 1334 to 1336 support the fixed sample, bounds and state interpretation. Page 1141 describes a separate monitor buffer; its scheduling cannot be assumed here.
- **UNKNOWN:** Connector pins, vehicle sides, physical voltage accuracy, nonempty monitor behavior and operation under other startup or closed-loop conditions remain unverified. The fixed task ran, but its 8:70F3 branch did not. No conclusion about monitor readiness or vehicle operation follows.

**Validation:** The additive X5 overlay rendered 29 distinct new symbols in SAD 4.0.14.3. Stock, matched X4 and X4 plus X5 agreed on 62,827 ordered rows, 19,640 control-flow records, seven fill spans and all 221,184 image bytes. No task-table retyping was needed.
