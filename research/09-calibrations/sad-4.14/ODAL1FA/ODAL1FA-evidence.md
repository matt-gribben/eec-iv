# ODAL1FA stock: acquisition and monitor evidence

The six-pass overlay adds 91 names to SAD without replacing existing definitions. It distinguishes sampled channels from selected calculations. In particular, this calibration uses cylinder-head temperature in the normal coolant path and takes the secondary-air controller's short return.

## Scope and verification

- **FACT, binary:** SHA-256 `986bd82ab64c967f6674ff7bc862257c1b28be669d69757f87f854e9b2a6a359`. The compact image is 216 KiB, banks 0, 1, 9, 8 in file order with bank 1 short. Its identifiers are at 9:FF06 and 9:FF14. The cylinder count at 1:5C0C is eight; the automatic selection at 1:5EF2 is nonzero and is tested at 8:5308. The variable-cam selection at 1:5BEA is zero and the 8:3BD7 path clears 1458 and 074A.1. These are software observations, not a positive vehicle or valve-count identification.
- **FACT, reproducibility:** Append `ODAL1FA-overlay.dir` once to the corresponding stock SAD directives, retaining the matching comments. SAD 4.0.14.3 reproduced the starting listing and message file byte for byte. Each cumulative pass kept all 62,827 ordered address/byte rows, seven fill spans and 19,640 control, vector and stack records. All 221,184 bytes matched the image. Each addition appeared at its requested address in the SAD message file and was rendered in the listing. Unchanged disassembly is not proof that every original code/data boundary is correct.
- **FACT, observation R1:** From reset, with no ledger, default emulated peripherals and no engine plant, 0.20 simulated seconds at 9 million states/s produced 213,225 instructions, zero watchdog resets, zero illegal instructions and 217 pre-instruction logpoint events. This is a software path check, not a vehicle test. It establishes neither plausible sensor levels nor monitor completion.
- **Notation:** Hexadecimal CPU addresses use bank:PC for ROM, bare addresses for low RAM/registers, and explicit bank 1 for high data. SAD may prefix RAM symbols above 03FF with its default data bank. CRAI8 page numbers refer to the electronic page sequence. CRAI8 is comparative evidence only. No calibration changes were made.

## P1: acquisition and temperature, 9 names

**FACT:** Vectors 1:A740 and 1:A87E reference 8:264D. The first stream begins at 1:9350. Each record has a channel byte and a little-endian destination. The code submits the request at 8:2652, waits at 8:2658, checks the returned tag at 8:2660, then writes through R36 at 8:2674. The terminator at 1:937D separates 15 records from the eight serial records at 1:937E. The serial path uses the version-selected request and response fields at 1:9308 through 1:930F, combines R19:R17, checks R15 and stores at 8:26C4. R1 matched all 90 on-chip and 60 serial destination events to the corresponding descriptors.

| Channel, hex | RAM | Consumer and confidence |
|---|---|---|
| On-chip 3 | 01C6, 01C8, 01CA, 01CC | **FACT:** 8:4E75 through 8:4E8E sums four words with carry, shifts right twice and writes 01CE. The fourth sample is 01CC, not 01A8. **INFERENCE:** throttle, consistent with CRAI8 p. 522 §8.1.2.1. |
| On-chip A | 0468 | **FACT:** 1:5DA7 selects the input path at 8:47BF. 8:4805 uses 1:2088 or 1:615C, selected by 0065.3, writing 0462 at 8:4822. The averaging path uses 1:3A5C at 8:4904, then 0464 and 0460. **INFERENCE:** two-range CHT, CRAI8 pp. 3249–3250. |
| On-chip 8 | 15DE | **FACT:** sampled, but 1:7A40 is zero, so 8:499D through 8:49A3 bypasses the 8:49A5 direct sensor read. The normal alternate path at 8:4B28 takes 0460 through 1:81B6 and writes 00D2 at 8:4B3B. R1 reached that store five times. **INFERENCE:** coolant derived from CHT. |
| On-chip 9 | 15E0 | **FACT:** 8:3FBD through 8:3FCE uses 1:21CE, signed shift right three, result 1518. R1 reached the store five times. **INFERENCE:** intake air temperature, CRAI8 p. 3209. |
| On-chip 7 | 019C | **FACT:** pressure input to 9:49B7, not the sole writer's output. See P6. |
| On-chip 0, 1, 2 | 01B8, 01BA, 019E | **FACT:** readers 0:CFCE and 8:9C31, 9:212D, 0:D0F8 and 8:9986 respectively. **INFERENCE:** fluid temperature, pressure and range-related inputs. Connector assignments remain separate evidence. |
| On-chip 5, 6, C, F | 11D4, 01C2, 0216, 019A | **FACT:** readers 8:3BFF, 8:4364, 0:BB78, 9:231A respectively. **UNKNOWN:** exact external load or switch for each from software alone. |
| Serial 2, 3, 4, 5 | 01A0, 01A8, 01A4, 01AC | **FACT:** 8:26E5 reuses the final two records at 1:9390 for channels 2 and 3. R1 saw 12 samples of each and six each of 4 and 5. See P5. |
| Serial 8, 9, F, 11 | 0196, 1268, 01BE, 15E2 | **FACT:** readers 8:4E39, 8:B3B8, 0:C5C6 and 0:C5EB. **INFERENCE:** supply measurement, transmission monitor, fuel level and reference. |

## P2: airflow acquisition and interpolation, 13 names

**FACT:** 8:3B8B explicitly selects serial channel 1 outside the main scan. The checked word goes to 01C0 at 8:3BC3, then 1:2156 feeds 8:28A3 and 8:3BD0 writes 1354. Independently, 8:228A through 8:228F seeds 135E with the same curve address. Calls at 0:3947 and 0:3A42 target 0:4D9C, which uses 1:2062 shifted right one to index 1:9314, 1:9316 and 1:9318. The accepted R19:R17 pair is stored at 0:4DCA. A cached pair match uses the existing ordinate; otherwise four-byte steps at 0:4DDE or 0:4DE9 bracket the sample, followed by interpolation at 0:4DF6 through 0:4E0E. The cursor and result return to 135E and 1354.

**INFERENCE:** This is the mass-airflow transfer, supported by the common raw and converted destinations and the low bound and speed-qualified high bound at 0:4E1D through 0:4E3A. CRAI8 pp. 2238–2239 §21.1.3.1 describe the same diagnostic pattern. **UNKNOWN:** R1 did not reach the foreground 0:4DCA store. The direct reader and cached path should not be conflated with an on-chip channel.

## P3: catalyst, 22 names

**FACT:** The 8:FD25 call to 9:664E reaches the inherited `ftp_monitor` label. R1 saw four entries. The routine clears the 1610 timer under underspeed at 9:6669, loads the two nonnegative downstream signals at 9:6681 and 9:6684, filters TP into 065E and stores the scaled absolute deviation at 0660. Comparisons include start history, temperature, 1:2654 against load and 1:2656 against relative throttle. Readiness at 9:6740 is 0086.0, distinct from local 0691.0. The branch at 9:6748 clears a local bit, not 0086.0. A separate transition at 9:6759 clears that readiness bit.

**FACT:** 9:6850 forms elapsed ticks and updates switch intervals. At 9:68DD two nine-word arrays beginning at 1:25BA and 1:25CC define strict lower and upper bounds on air mass. The result at 9:690B is a one-based cell in 068B or zero. 9:6910 consumes the index. The reporting helper 9:67FC checks oxygen monitor state and paired flags at 08AE/08AF, refers to diagnostic slots 0900/0902, and sets 0085.0 at 9:6842. The separate thermal update at 8:F2D3 uses 1:4194 with air mass at 8:F555 through 8:F55D; its loss term reaches 115E and the subtracted result 1154 at 8:F573.

**INFERENCE:** CRAI8 pp. 1063–1065 §10.2.4.1, 1071–1072, 1078–1079 and 1095–1098 support a catalyst efficiency monitor and a distinct exhaust thermal model. Here `ftp_monitor` is not a fuel-tank pressure identification. **UNKNOWN:** Neither an actual catalyst result nor an exact DTC translation follows from R1 or those RAM slots alone.

## P4: secondary air, 17 names

**FACT:** The 8:FD0D call enters 9:5CF1. The comparison at 9:5E2F reads 1:4439, which is zero on this image. At 9:5E36 the code calls 9:5F0D and returns via 9:5F0B. R1 saw four calls at the short path and none at 9:59DB. The short helper handles a response and status progression rather than running the normal flow test. The inherited monitor mask byte at 1:7ED1 also has bit 3 clear when read by 0:EA46.

**FACT:** The alternate code still exists. It contains the start-temperature curves 1:443A and 1:4446 at 9:5A50 and 9:5A76, paired mixture comparisons against 1:8E14, state bytes 02D6/02D7 and paired ages 16C9/16CA. The direct monitor bit sites are 9:5BCA for 0086.3 and 9:5F08 for 0085.3. These are static identifications, not reported test results.

**INFERENCE:** The short return and response logic match the secondary-air no-hardware handling in CRAI8 pp. 2179–2180 and 2183–2184, with the alternate path comparable to pp. 2202–2204. **UNKNOWN:** No active pump driver, pump current, relay polarity or fitted vehicle hardware is established by the monitor code.

## P5: oxygen feedback, 14 names

**FACT:** 8:70BF requests the fast serial pair. The calls at 8:70DD and 8:70E8 use indices 0 and 1 and byte offsets 0 and 2. At 0:C403 the input stride is eight bytes from 01A0. 0:B525 and 0:B538 share a signed conversion tail at 0:B543. 0:C41A and 0:C41F publish the transfer and adjusted pairs at 1:F068 and 1:F06C; the adjustment references 1:27DE and indexed 1558. At 0:A3BC the background calculation reads the staged transfer. Its preceding indexed raw load alone does not prove which value supplies the calculation.

**FACT:** At 0:A36F and 0:A392 the other two inputs feed 0:B538. Signed values reach 01B4/01B6 and the nonnegative versions 01A6/01AE. These are the same words passed into the catalyst path. The helper at 0:A4E6 increments without storing a wrapped zero. The monitor at 0:A55B averages load into 0438. 0:A893 evaluates readiness; 0:A8AB and 0:A8B0 write opposite states to 0086.5. The 0085.5 write at 0:A829 is separate. R1 saw six events per nonnegative output and 12 upstream transfer events.

**INFERENCE:** Upstream/downstream roles agree with CRAI8 pp. 1120–1127, 1293–1295 and 1334–1335. **UNKNOWN:** The conversion arithmetic is not an independently calibrated voltage scale or proof of exhaust mixture, bank orientation or closed-loop operation.

## P6: EGR, 16 names

**FACT:** The 8:FCD7 wrapper leads through 9:481E to 9:48A9. The 019C word has an initialization writer at 9:388F as well as the ADC writer. 9:4932 and 9:4983 support separate reference estimates. The 9:49B7 measurement uses the averaging call at 9:49C7, updating 0192 at 9:49CA. R1 saw seven events there. The 8:837D call enters 9:3BDD. Its selector at 1:5C0D equals one; 9:3C15 writes 0086.6. The pressure value is checked at 9:3C63 through 9:3C87. Other code sets 0085.6 at 9:455B and 9:47CC and clears it at 9:4569.

**FACT:** 0:6EB5 through 0:6EC1 normalizes speed 0186 through 1:2068 into 145A. 9:39C0 through 9:39CC normalizes load 01E4 through 1:2282 into 0178. The two indices feed both 1:3362 and 1:5C52 at 9:39E1 and 9:39FC with a ten-column argument. 1:5C0E and 1:5C2E supply coolant and air-temperature factors. At 9:3B9A through 9:3BA2 the byte at 1:F111 is halved into 1:F110. That derivative is consumed in the catalyst window at 9:6792.

**INFERENCE:** CRAI8 pp. 1663–1665, 1671–1673, 1682 and 1698–1699 support an EGR flow model and differential-pressure feedback. **UNKNOWN:** Neither the physical pressure transfer nor the valve duty and delivered gas flow was validated. The four observed OBD entries are not evidence of monitor completion.
