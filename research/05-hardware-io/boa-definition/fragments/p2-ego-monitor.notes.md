# p2-ego-monitor: why no oxygen-sensor wire fault stores a code in 1GAA, and what KOER sends

Question (from the wire-fault runs `runs/faults/run_ego*`, `cruise_ego*`): EGO1 (ad11) and EGO2
(ad4) at 0 or 1023 counts store no continuous code, yet the CM code table 0x22C2 lists 171-178.
Every address is 1GAA's. Labels: **FACT** = code, bytes or a cited run; **INFERENCE** with its
reason. Runs are in [`../runs/p2-inputs/`](../runs/p2-inputs/), `koer_ego*.jsonl` with their logs.

## 1. Who stores a continuous-memory code (FACT, code)

- KAM code bits 0x0724-0x072D are set in two places only. The first is 0x3682-0x3697, inside
  the fault-filter routine 0x3603 (entries 0x3601, 0x35EF and 0x360B). The second is 0x4616-0x4631,
  the ignition monitor; its indices 46-51 come from the byte table 0x45E7.
- `xrefs` and the walked and linear listings find no other set. 0x35C0-0x35D6, 0x3314-0x3338 and
  0x30C4 only clear bits. The KAM index is also the entry in the CM table, so 171 is index 14,
  172 is 15, 173 is 16, 174 is 17, 175 is 18, 176 is 19, 177 is 20 and 178 is 21.
- How 0x3603 works:
  - It takes the index R14 and a failure-bit byte R17.
  - Its counter is 0x017C + index, its threshold [0xD8CE + index] (Rfe + 0x1DC) and its up count
    [0xD919 + index] (Rfe + 0x227).
  - When the up count is 0, `je 0x3646` (0x3637) skips the counting up altogether. The counter
    only falls, so the code can never be stored.
  - Otherwise each pass that sees the fault (R4f.1) adds the up count (0x3668), and the code is
    stored once the counter is above the threshold (0x3670-0x3697).
- Calls with an inline index (31 sites, every argument decoded) never pass indices 14-21.

## 2. The EGO and adaptive-fuel monitor that would post 171-178 (FACT, code and bytes)

- **Where it runs.** It is in the continuous self-test, 0x2A30-0x2BCB, inside function 0x2820.
  It runs once for each bank: R22 = 0 for bank 1, R22 = 2 for bank 2, which takes the second
  pass when [0xD702] = 2 HEGOs (0x2BCE-0x2BD8).
- **What it flags.** It builds fault bits in R3c:
  - bit 0: the adaptive word [R22 + 0x704] is at one of its limits (0x2B01-0x2B0F);
  - bit 1: the sensor has not switched and reads lean (R4b.4, Rea.7 clear);
  - bit 2: the sensor has not switched and reads rich;
  - bits 3 and 4: switching-ratio tests in RPM and Load windows (0x2B5E-0x2BC3).
- **How it posts.** At 0x2BC6 it calls 0x3729 with a list for each bank. 0x3729 calls 0x360B
  once per entry, with the fault seen when that bit of R3c is set.
  - Bank 1 list (0x2BE9): indices 14, 15, 16, 17, 34, which are 171, 172, 173, 174, 194.
  - Bank 2 list (0x2BDE): indices 18, 19, 20, 21, 35, which are 175, 176, 177, 178, 195.
- **Why it can never post in 1GAA.** Indices 14 to 35 (171-178, 194, 195 and everything between)
  have up count 0 at 0xD927-0xD93C and threshold 255 at 0xD8DC-0xD8F1. For comparison, ANY1.bin
  (its own 0xD937 and 0xD8EC blocks) has up count 50 and threshold 200 for 171, 173, 174, 175,
  177 and 178. Its 172 and 176 are 0 and 255, off as in 1GAA.
- **Conclusion (FACT).** 1GAA's calibration turns these monitors off. No sensor state can store
  171-178, so no real wire fault (short to ground, short to VREF or open) on a real car can.
  "No code" in the runs `faults/run_ego*` and `cruise_ego*` is the module's true behaviour.
- **What a stuck sensor still does.** The 60 s no-switch flags 0x0710.6 (EGO1) and 0x0710.5 (EGO2)
  ([0xCCB6], 0x66F6-0x672B; see p2-inputs.notes.md) feed this monitor at 0x2AAE, the closed-loop
  chain at 0x72EF-0x7306, and 0x765A, 0x7E26 and 0x855D. At 0x72F3-0x7306 they set Ref.1 when
  every fitted sensor's flag is set. Nothing else in the module tests an EGO reading for range.
  The raw words [0x0118] and [0x011A] have only two readers each: the switch detector at
  0x669F/0x66C2 and the KOER filter at 0x4164/0x4183 (`xrefs`). KOEO has no EGO step.

## 3. KOER sends EGO codes directly (FACT, code and runs)

- **The code (0x3CEE-0x3D70).** The step waits for the filtered RPM 0x0108 to reach [0xD738]
  (3600, 900 rpm). It then drives Lambse 0x0360/0x0362 rich and lean (0x3E14-0x3E57, limits
  [0xD730] and [0xD732]).
- **What it reads.** It watches R2b.7 and R2b.6, which say the filtered EGO1 or EGO2 word
  (0x01E4/0x01E6, filters at 0x4160-0x4197) is above 0xD5C0, 855 counts, the lean side in 1GAA.
- **What it sends.** The codes go straight into the KOER result list (scall 0x3B9A with an inline
  BCD word); they are never stored in KAM.
  - A sensor never seen lean sends 173 (bank 1, 0x3D2B) or 137 (bank 2, 0x3D32).
  - A sensor never seen rich sends 172 (0x3D65) or 136 (0x3D6C).
  - 176 and 177 appear nowhere but in the CM table (the other matches of their BCD words in the
    image are inside instructions).
- **Runs.** The built-in KOER, warm idle with the brake and the goose, the fault applied 5 s
  before the test at the ledger's wire-fault level (`fault egoN short-ground|short-vref keep`).
  No KAM code was stored in any of them.

| Input | Fault | Raw word read | KOER fast block | Run |
|---|---|---|---|---|
| EGO1 ad11 | short to ground | 65472 (1023 counts) | **172** (no switching, lean, bank 1) | `koer_ego1_short_ground` |
| EGO1 ad11 | short to VREF | 0 | **173** (rich, bank 1), 538 | `koer_ego1_short_vref` |
| EGO2 ad4 | short to ground | 65472 | **136** (lean, bank 2) | `koer_ego2_short_ground` |
| EGO2 ad4 | short to VREF | 0 | **137** (rich, bank 2), 538 | `koer_ego2_short_vref` |
| either | open | not run | INFERENCE: 173 or 137 if the open line rests at 855 counts or below (the ledger's 512), 172 or 136 above it | the open bias is UNKNOWN |
| either | any, KOEO or running | | no code (section 2) | `faults/run_ego*`, `cruise_ego*` |

- **The 538 is not traced.** It appeared with a short to VREF: insufficient RPM change during the
  goose. The module reads the bank as rich, leans it to its limit, and the goose then falls short.
  That account is INFERENCE and is not traced here.
- **The pairing is consistent.** The bank-2 codes come from EGO2 on ad4, as the ledger's pairing
  says (run `ego_pairing`).

## 4. Input-stage polarity

- **What the code shows (FACT).** 1GAA treats a high count as lean: `cmpw R14,0xD5C0` at 0x66A3
  and 0x66C6, and the KOER test above.
  - Run `ego_pairing` (GTAS4.md section 5): 896 counts makes the module enrich.
  - The KOER runs above: a constant 1023 counts makes KOER report "lean" (172/136), and 0 counts
    reports "rich" (173/137). That matches Ford's descriptions of the codes.
- **What a short to ground reads.** In these runs it reads 1023 counts, but only because the
  ledger's `short_ground = 1023` says so, and that value is INFERENCE: an inverting input stage,
  as GUFB's.
  - The ROM cannot show the hardware. It holds no range test on the EGO channels and no bias, so
    it cannot tell an inverting stage from a non-inverting one with inverted software.
  - What the ROM does decide is the code each reading gives. If a short to ground in fact read 0
    counts, it would give 173/137 instead of 172/136.
  - The board's input circuit or a measurement on a real module would settle it.
- **Open lines.** The level an open EGO line reads is UNKNOWN, as the ledger already says.

## Blockers

- The polarity of the input stage in counts (section 4) needs hardware evidence. The ROM decides
  only the code for each reading.
- I did not run the open-line case: the open level is UNKNOWN.
- The 538 that comes with a short to VREF is not traced.
