# CRAJ0 AOL3 | Front and rear oxygen samples

**FACT:** The front samples came from the fixed-rate path, not the monitor queue. The rear samples came from the main scan. The background routine published the new values on its first completed pass after a change, but wrote the corresponding J1979 bytes from the previous pass.

## Channel map

The test used the external converter, not the on-chip A/D. Addresses below are hexadecimal RAM offsets. The signed and nonnegative columns refer to background results. Bank numbers are logical software designations, not verified vehicle sides.

| External channel | Sensor | Raw | Fixed signed / adjusted / filtered | Signed | Nonnegative | J1979 byte |
|---:|---|---|---|---|---|---|
| 2 | Bank 1 front | 0156 | 13B2 / 13B6 / 13BA | 0166 | 0158 | 113D |
| 3 | Bank 2 front | 015E | 13B4 / 13B8 / 13BC | 0168 | 0160 | 1140 |
| 4 | Bank 1 rear | 015A | Not used here | 016A | 015C | 113E |
| 5 | Bank 2 rear | 0162 | Not used here | 016C | 0164 | 1141 |

## What the experiments established

Six fresh stock starts covered a symmetric control, four isolated channel changes and a channel exchange. Each run stopped 20 times at 8:3440, just after the oxygen background block. Changes were made only between completed passes after the initial setup.

- **FACT:** 8:3334 stored the raw words unchanged. Bit 5 carried sign, not bit 15. Raw 0x4000, 0x4020 and 0x8000 yielded +427, -427 and +854 internal units. Negative samples survived in the signed words but produced zero in the nonnegative outputs. The front switchpoint correction was zero under these conditions.
- **FACT:** The fixed task sampled the front pair once or twice between background boundaries. At 0:BDE8 the background helper read the latest fixed signed pair, not the raw argument or the filtered pair. The stores at 0:9CF7 and 0:9D0E wrote the same signed value on either side of the adaptation call. Only the second shows up as the last writer.
- **FACT:** The rear calculations ran first, bank 1 then bank 2. The front calculations followed, bank 2 then bank 1. The reporting stores at 0:9C3E through 0:9C72 ran before both updates. This is a one-pass delay in the reporting buffer, not in the converter.
- **FACT:** The foreground gate at 0:236C consistently took the path that clears both queue offsets. No producer or consumer activity was observed. This does not establish whether a warm or closed-loop run would use the queue.
- **INFERENCE:** The fixed signed handoff and separate queued monitor match the distinction in CRAI8, pages 1141–1142 and 1333–1334. The ODAL1FA and BWAK3N2 listings also show the fixed handoff and double store, but use different addresses.
- **UNKNOWN:** These experiments do not establish electrical pin assignments, physical voltages, closed-loop correction, monitor readiness or on-wire diagnostic response time.

The supplemental x5-oxygen.dir adds 31 reached instruction labels. SAD 4.0.14.3 preserved the matched X4 rows, bytes, direct transfers, skips and fill spans.
