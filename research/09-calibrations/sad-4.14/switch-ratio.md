# X1: three versions of the catalyst switch-ratio calculation

The inherited `ftp_monitor` name here belongs to the **catalyst monitor**. It is not evidence of a fuel tank pressure read. Preserve those names: the CRAI8 strategy book itself uses the FTP family of names for the counter, switch filter and air-mass cell functions. Identify an actual tank pressure path independently from the connector, converter channel and consumer.

## Calculation and storage

**FACT, SAD 4.0.14.3:** Each call enters a loop with a word offset. The corresponding flag-byte index is half that offset. A previously completed bank skips the arithmetic. In the compute arm, a zero denominator produces zero. Otherwise the double-width numerator is shifted by six, divided by the denominator, and limited to 128 on overflow or an unsigned result over 128. This is a switch-count ratio, not percent catalyst efficiency or a temperature.

| Site, hexadecimal | CRAJ0 AOL3 | ODAL1FA | BWAK3N2 stock |
|---|---|---|---|
| Call to ratio routine | 0:8CA1 to 0:8F11 | 9:67CC to 9:6A16 | 0:B966 to 0:BBAA |
| Zero denominator / divide / clamp | 0:8F34 / 8F41 / 8F4C | 9:6A39 / 6A46 / 6A51 | 0:BBCD / BBDA / BBE5 |
| Front total / rear total RAM bases | 06A8 / 0706 | 08A6 / 08AA | 07D8 / 07DC |
| Raw ratio store to RAM base | 0:8F50 to 1542 | 9:6A55 to 066E | 0:BBE9 to 1068 |
| Minimum total pair, bank 1 | 1:27C2 | 1:2618 | 1:2588 |
| Accepted copy in RAM | 0:8F6E to 153E | 9:6A73 to 066A | 0:BC07 to 1064 |
| History boundary / seed, bank 1 | 1:279E / 27AA | 1:25F4 / 2600 | 1:2564 / 2570 |
| History store in RAM | 0:8FC8 to 06AE | 9:6AC9 to 087E | 0:BC5D to 07B0 |
| Comparison pair, bank 1 | 1:27A2 | 1:25F8 | 1:2568 |
| Mark done in local flag byte | 0:8F73 | 9:6A78 | 0:BC0C |
| Set above-limit result | 0:8FE2 | 9:6AE3 | 0:BC77 |
| Final result-byte store | 0:8FEE to 0670 | 9:6AEF to 08AE | 0:BC83 to 07E0 |

**FACT:** The raw store precedes the minimum-total comparison. An observed raw ratio alone does not establish that the bank accepted a sample, updated history or completed the monitor. In CRAJ0 the above-limit result is bit 5 of the byte at 0670 plus the byte index, while count completion is bit 6 at 070A plus that index (0:8FF3). ODAL1FA and BWAK3N2 instead update bits 7 and 6 of a common per-bank byte. Do not transplant the CRAJ0 flag map. The addresses labeled bank 1 are ROM addresses, not exhaust-bank identifiers.

**INFERENCE:** The numerator is rear transitions and the denominator front transitions. Evidence is the linkage to the two event counters, the CRAJ0 per-bank identifiers, the corresponding clear routines and the independent algorithm in CRAI8. For ODAL1FA follow the paired increments at 9:69DD and 9:69EC, then the clears at 9:6B00 and 9:6B12. In BWAK3N2 compare 0:BB71 and 0:BB80 with 0:BC94 and 0:BCA8. The word offsets are 0 and 2, not hardware channel indices. On CRAJ0 inspect 0:8FFB before assuming a second iteration.

## Recheck and limits

Use the CRAI8 strategy book, PDF pages 1051–1052 for module relationships, 1053–1056 for ratio resolution and flags, 1061 for calibration roles, 1073 and 1075–1076 for counting and acceptance. These are references to the supplied book, not addresses imported from it. Cross-check the SAD instruction operands, not just the generated expressions: at CRAJ0 0:8FDB the displayed constant comparison obscures a register compare at 0:8FD8.

**UNKNOWN:** A reached wrapper, thermal model or output command is not a completed efficiency test. To confirm an actual acceptance, observe the denominator comparison, the accepted copy and the corresponding flag commit for the same bank. No forced flag, calibration edit, monitor override or hardware operation was used.
