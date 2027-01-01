# ODAL1FA X4: AD7 pressure, estimated EGR flow and feedback

**FACT.** Changing AD7 changed both the filtered reading and the pressure calculation. It did not produce a nonzero EGR flow estimate, feedback error or command in these runs. Positive differential pressure alone is not evidence of modeled flow.

## Acquisition and pressure

**FACT.** After the supplied 200,000-instruction boot, the three matched runs held external channel 1 at 24576, nominal PIP at 1,200 rpm and the same HSI6 signal. Only AD7 varied. Each on-chip scan starts at 8:264D. The descriptor at 1:9365 selects channel 7. The returned tag was seven at 8:2660, and 8:2674 wrote the input multiplied by 64 to 019C. Count scans at 8:2679 with descriptor pointer 937D, not at the shared serial return. The startup write at 9:388F is not a conversion.

**FACT.** These are derived comparisons of raw firmware words at matched scan counts, not pressure units or simultaneous sensor readings. Each run completed 20 scans. The pressure routine and ADC scan operate at different rates.

| AD7 setting | 0192 at scan 12 | F104 at scan 12 | 0192 at scan 20 | F104 at scan 20 |
|---:|---:|---:|---:|---:|
| 320 | 20630 | 2147 | 20505 | 2111 |
| 512 | 31813 | 5343 | 32628 | 5577 |
| 704 | 43005 | 8545 | 44762 | 9047 |

**FACT.** The measurement filter at 9:49B4–49CA updates 0192 from 019C except when both crank and first-PIP flags are set. The pressure path at 9:4A32 subtracts separately halved 083C from halved 0192, applies signed scaling and limiting, then stores F104 at 9:4A64. With both generators delayed until scan 12 in three further controls, 083E moved with AD7 but 083C remained 13120. The engine-off reference is not the live subtraction operand here. Independent integer calculations matched all 216 measurement-filter updates and 228 pressure updates across both sets.

## Flow and feedback

**FACT, exercised.** All 228 flow evaluations took the closed-valve time branch at 9:4ABC–4AC0. Byte 16EF was 255 against 12; the curve path did not run. The zero estimate stored to F10E at 9:4B06 fed the ratio calculation at 9:3B37–3BA2. F111 is the filtered ratio byte; F110 holds its half and F11D holds half the unfiltered ratio byte. The inherited suggestion that 1368 duplicates F111 does not hold: 8:346D writes 1368 from a speed lookup. Each final observation had 1368 equal to 83 and F111 equal to zero.

**FACT, exercised.** The demand and enable tests left A6.6 clear. The target-pressure state F102 remained zero, the target in counts F106 remained 13120, and 9:4BD7 stored zero to F108. The controller cleared history at 9:4C4D. Both command word 018C at 9:4D9E and its scaled byte 0069 at 9:4DA8 stayed zero at the observed writes.

**FACT, static only.** The stock nonzero flow route uses 1:5CD4 at 9:4AEF and a pressure-dependent correction. The target route uses 1:5D04 at 9:4B58. The feedback subtraction at 9:4BC9–4BD5 shifts both operands right three bits separately, subtracts target from measurement and negates, yielding target minus measurement. This agrees with BWAK3N2 at 9:415F–416C. CRAJ0 at 8:63BC–63C8 lacks the final negation. Corresponding filter, pressure and flow stores are BWAK3N2 9:400D, 9:40AC and 9:40DD, versus CRAJ0 8:6272, 8:630C and 8:633F.

**INFERENCE.** The paths fit differential-pressure EGR feedback. CRAI8 parsed pages 1669 and 1672–1675 support the two curve roles, separate reference, filtering and closed-valve handling; page 1682 supports the flow ratio. Page 1676 describes the CRAJ0 subtraction direction, not ODAL1FA's final sign. The sign difference is local to the arithmetic, not proof of opposite actuator behavior.

**UNKNOWN.** Physical sensor calibration, wiring, delivered flow, active regulation and external valve response are unverified. The 19 additive symbols in `x4-pressure.dir` identify software operations and storage only.
