# N9XJ6 (WADE, AU Falcon): interrupts, timers and HSO, traced from the image (V2-R item 1)

One member: `research/09-calibrations/N9XJ6/roms/WADC (updated to WADE)(N9XJ6D7).bin`. Static trace only, with the same tools as [ATAFF.md](./ATAFF.md). Claim ids `N9XJ6-nn` are rows of [`N9XJ6.tsv`](./N9XJ6.tsv). Every `verified` value is `follow-up`: re-read by the tracer, with no independent verifier pass.

**Summary**
1. **Shape.** N9XJ6 is NGIC9-shaped (GW NGIC9.md), with different bytes (N9XJ6-02).
   - Live vectors: p17, p18, p30, p31 and p32, with bank-8 handlers.
   - Masks: HSO #1 = 0x0000; HSO #2 = 0x01C0; I/O = 0x00, or 0x02 after the companion probe.
   - So p18 is never unmasked, and no HSO0-15 interrupt can ever occur (N9XJ6-05 to -08).
2. **Timing.** Every interval is NGIC9's scaled by 7/8.
   - Tick: 219 ticks, drift-free.
   - p31: a fixed 1,750 ticks from one calibration word. NGIC9 switches between 6,000 and 2,000 on byte 0x0B77; N9XJ6 has no such switch.
   - p32: 4,375 ticks.
   - The implied crystal is 21 MHz, if NGIC9's constants mean 24 MHz (INFERENCE) (N9XJ6-15 to -23).
3. **Watchdog.** Kicked in the tick body on every 8th pass. There is no gate counter. The tick has no LSI loopback, so H1 does not apply (N9XJ6-18, -30).

## Method and coverage

- **Walk.** As ATAFF.md, plus seed 8:2ECF, the HSOF coroutine start (a `push [R68+E0]; ret` target). 17,340 walked instructions.
- **Gaps.** 10,784 bytes are not walked (N9XJ6-29). The HSO event-queue code at 8:2C44-2D73 is reached only through record code pointers. Its HSO writes are listed from a linear decode (leads). It writes no mask or pending register.
- **Gap scan.** The byte scan for direct mask, pending and watchdog encodings found 20 hits. All lie inside other instructions or inline bytes (N9XJ6-10).
- **Effect on the "never" claims.** The never-unmasked claims (p18, HSO0-15) rest on the list of 0x08/0x12 writes in walked code. Some unwalked code exists with no entry found, so those rows are INFERENCE (N9XJ6-08).

## 1. Vectors (GW §a)

| Prio | Cell | Bracket |
|---|---|---|
| 17 | 8:A021 | **[gated R99.7]** (probe: reg 0x54 = 2, reg 0x50 = 0x10) |
| 18 | 8:2D74 | **[masked]**: I/O mask bit 2 is never set |
| 30 | 8:2E04 | tick |
| 31 | 8:4340 | |
| 32 | 8:6B2B | |
| others | d (8:3081) | |

- **Stubs.** Bank 8 uses 3-byte ljmp stubs at 8:2072+3p. Banks 0, 1 and 9 use `rombank 8; jump` (N9XJ6-05).
- **Nesting** is by design, as in NGIC9:
  - the p30 body runs with only p30 unmasked (N9XJ6-17);
  - p31 lets p30 in (N9XJ6-20);
  - p32 lets p30 and p31 in (N9XJ6-22);
  - p17 runs with I set after its first chip read (N9XJ6-14).

## 2. Enable (GW §b)

| | N9XJ6 |
|---|---|
| 0x08 | **0x00** from byte 0x0BB0 at 8:243C; 0x02 once R99.7 is set; 0 inside each handler, restored on exit |
| 0x12 | **0x0000** at 8:2440 and in each handler |
| 0x16 | **0x01C0** at 8:2444; 0x0040 in the p30 body and p31; 0x00C0 in p32 |
| Pending clears | 8:2167, 2169, 216B (boot only) |
| First EI | 8:23E4 (N9XJ6-12) |
| Mask routine, cadence | 8:23EB: boot 8:2176, then the end-of-list task (8:2645) once per list pass |
| p17 gate | R99 bit 7, set at 8:9FE8 |
| HSI mask | 0xFB, or 0xEB while R86.4 (N9XJ6-07) |

## 3. HSO (GW §c)

| Use | N9XJ6 |
|---|---|
| Software codes | 0x96 tick (slot 0, manual load); 0x97 p31 (slot 1); 0x98 p32 (slot 0x12) |
| Injectors | the event-queue commands Rbd (+2/+4) and 8:2741; values not traced. No interrupt is possible (0x12 = 0) |
| HSO6, HSO8, HSO9, HSOC, HSOF | 0x26/0x06; 0x28/0x08; 0x29/0x09 (slots 0x14/0x15); 0x2C/0x0C; [0x0960] = 0x2F/0x0F from the coroutine |
| Timer select, 0x10-0x15, 0x99-0x9F | never |
| Tick re-arm | Rb8 += 0xDB = 219, drift-free; it restarts from the entry time when more than 0x36 ticks late |

## 4. Timers, HSI, A/D (GW §d)

| | N9XJ6 |
|---|---|
| Master timer | retry idiom; never written |
| Tick / p31 / p32 | 219 / 1,750 (cal 1:2196) / 4,375 ticks, each drift-free with a late restart |
| Crystal | 21 MHz implied (INFERENCE, N9XJ6-23) |
| A/D | immediate only |
| HSI | FIFO drained from p30 through 8:2D7F; the data byte goes into Ra0 (8:2DA4) |
| 0x1A | 0x00 |

## 5. Watchdog (GW §e)

- **Tick.** `incb R5` at 8:3017 on every 8th body pass, with no gate counter.
- **FIFO drain.** `clrb R5` twice per entry (8:2DAD/AF).
- **Others.** N9XJ6-28.
- **0x1B bit 6.** It is read at 8:24D7 for the reset counters (word 0x0404 on a watchdog reset, else word 0x0402) (N9XJ6-03).

## 6. §f.2 row for N9XJ6

| Must be taken, no stimulus | With a stimulus | Must never be taken | p30 observable | HSI-side observable |
|---|---|---|---|---|
| p30: one per 219 ticks on average (drift-free). p31: one per 1,750 ticks for the whole run. p32: one per 4,375 ticks | p17 only after the probe (H4 lifted) | **p18**, even with HSI0 edges; p0-16, p19-29, p33-39 | word **Rb6** +1 per entry (8:2E11); byte **Rb5** +1 per body pass (8:3003); **Rb8** += 0xDB per entry (8:2F2F); word **0x0AD8** = timer at entry. p31: word **Rd4** +1 per entry (8:435C). p32: Re0 += 0x1117 per entry | count(18) = 0, and HSI data serviced from inside p30: byte reads of 0x0D at 8:2DA4, with Ra0 following the pins |

- **H rows.** H2/H3 (boot 0xE5 → 0x65 and the A/D exchanges), H4, H6, H8. A new LSI D low-7 echo is needed for 8:BF6E (N9XJ6-30). H1 does not apply.
- **Proof 2.** As NGIC9: the HSO sources are p30, p31 and p32. The proof is count(18) = 0 with edges, plus the drain inside p30.

## Open points

1. The event-queue record format and its commands. They cannot raise an interrupt (0x12 = 0), so they matter only for V4 (channels).
2. The value of R24 at the 8:E259 call to the send helper 8:432E.
3. No verifier pass yet.

## Plan deltas

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| V2-R oracle | NGIC9 rows: p31 6,000 → 2,000 after ~1.53M ticks | N9XJ6 is NGIC-shaped, but its p31 period is a fixed 1,750 ticks. Tests must not reuse NGIC9's p31 rows for N9X | N9XJ6-20, -21 |
| V2d (clock) | NGIC9/NGICA2Z 24 MHz (K9) | N9X images scale every NGIC constant by 7/8 (21 MHz implied); a per-image crystal is needed | N9XJ6-23 |
| V2e (HSO) | NGIC tick 250 | N9X tick 219, p32 4,375 | N9XJ6-15, -22 |
| V2b/V2e (expander) | H3 for LSI A | LSI D low-7 echo needed for 8:BF6E (as ATAFF, PYAF2) | N9XJ6-30 |
