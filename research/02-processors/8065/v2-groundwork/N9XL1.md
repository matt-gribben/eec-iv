# N9XL1 (WANA, AU Falcon): interrupts, timers and HSO, traced from the image (V2-R item 1)

One member: `research/09-calibrations/N9XL1/roms/WANA AU1 (N9XL1N6).bin`. The method and tools are those of [N9XJ6.md](./N9XJ6.md). Every address here was traced in N9XL1's own bytes, not carried over from N9XJ6. Claim ids `N9XL1-nn` are rows of [`N9XL1.tsv`](./N9XL1.tsv). Every row is `verified` = `follow-up`.

**Summary.** N9XL1 has the same design as N9XJ6, at shifted addresses (N9XL1-02).
- **Live vectors.** p17, p18, p30, p31, p32 (N9XL1-04).
- **Masks.** HSO #1 = 0x0000; HSO #2 = 0x01C0; I/O = 0x00, or 0x02 after the probe. So p18 is never unmasked (N9XL1-05, -06).
- **Timing.**
  - Tick: 219 ticks, drift-free (N9XL1-10).
  - p31: 1,750 ticks, fixed, from calibration word 1:2198 (N9XL1-13).
  - p32: 4,375 ticks (N9XL1-14).
  - Crystal: 21 MHz implied (N9XL1-15, INFERENCE).
- **Watchdog.** Kicked on every 8th tick body, with no gate counter (N9XL1-12).

## Address map against N9XJ6

| Item | N9XJ6 | N9XL1 |
|---|---|---|
| Reset target, dispatcher, task table | 8:2480, 8:24FF, 1:814C × 0x5C | 8:25DF, 8:265E, 1:826E × 0x62 |
| Handlers p17, p18, p30, p31, p32 | 8:A021, 2D74, 2E04, 4340, 6B2B | 8:A893, 2F16, 2FA6, 4A81, 7300 |
| Mask routine / mask byte | 8:23EB / 0x0BB0 | 8:254A / 0x0B96 |
| HSI bit-4 condition | R86 bit 4 | R9E bit 7 |
| First EI | 8:23E4 | 8:2542 (plus 8:4A74 windows while IOS bit 0, N9XL1-08) |
| Tick timer word / lag word | 0x0AD8 / 0x0ADA | 0x0AD0 / 0x0AD2 |
| p31 entry / target words, period | 0x0ADE / 0x0ADC, 1:2196 | 0x0AD6 / 0x0AD4, 1:2198 |
| HSOF command byte / coroutine word | 0x0960 / 0x095A | 0x0958 / 0x0952 |
| FIFO drain / data register | 8:2D7F / Ra0 (8:2DA4) | 8:2F21 / R9F (8:2F46) |
| Watchdog kick | 8:3017 | 8:32C7 |

These differ from N9XJ6 (N9XL1-20):
- an extra boot exchange (LSO A = 0xE7);
- HSO6/HSOC boot sends through the helper 8:4A6F, gated by calibration byte [Rf4+CBC];
- HSOC only through that helper.

## §f.2 row for N9XL1

| Must be taken, no stimulus | With a stimulus | Must never be taken | p30 observable | HSI-side observable |
|---|---|---|---|---|
| p30: one per 219 ticks on average. p31: one per 1,750 ticks. p32: one per 4,375 ticks | p17 after the probe (H4 lifted) | **p18**, even with edges; p0-16, p19-29, p33-39 | **Rb6** +1 per entry (8:2FB3); **Rb5** +1 per body pass (8:32B0); **Rb8** += 0xDB (8:3183); word **0x0AD0** = timer at entry. p31: **Rd4** +1 (8:4A9D) | count(18) = 0, and byte reads of 0x0D at 8:2F46 with R9F following the pins |

- **H rows.** H2/H3 (0xE5, 0xE7 and the A/D exchanges), H4, H6, H8. The LSI D low-7 echo is needed for 8:CC61. H1 does not apply.
- **Boot EI windows.** During boot, the send helper opens one-instruction EI windows while IOS bit 0 reads 1. So an HSO model that reports "holding register busy" at boot creates interrupt windows before the tick is armed (N9XL1-08). INFERENCE: harmless, because nothing is pending then, and at that point the I/O and HSO #1 masks hold either their reset values or the boot routine's 0x00/0x0000.

## Open points

1. Event-queue commands (as N9XJ6).
2. No verifier pass yet.

## Plan deltas

The same as N9XJ6.md, plus:

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| V2b (interrupt hold-offs) | EI windows only where the GW tables list them | N9XL1's boot calls 8:4A6F (`di; jnb B0,Ra; ei; sjmp`). The V2b tests that check boot masking must read IOS bit 0 as 0 at boot, or expect these windows | N9XL1-08 |
