# PYAF2 (2L2AAC_PYAF246, 2002 Explorer Sport Trac 4.0 SOHC): interrupts, channels, A/D, ignition, DUCE/HLOS, PATS (V4-R, with V2-R oracle rows)

Image `research/09-calibrations/PYAF2/roms/2L2AAC_PYAF246.256k.bin` (on main since 0bfce5a; not on the
`eecv-research` branch). 256 KB, banks [0, 1, 8, 9], code in 0, 8, 9, calibration in bank 1, data bank 1
(`8:2444 b1,11,11`). Static only, as ATAFF-v4r.md: prebuilt `eec-dis`, byte reads and the scans in `tools/` (under `emulator/docs/plans/evidence/eec-v/research/v4r/`).
Reachability of the sites below was checked against the sibling V2-R walk (`tools/v2r-fam-b/out/PYAF2.walked.txt` in this folder,
read only; `tools/walkchk.py`): every code site cited in §1-§6 is a walked instruction, except data tables
(8:D9C8, 8:DA44), range ends, and the DTC record sites of §3 and §5 (9:64AD, 9:986C-9:9BBA, 9:D7F0), which
`tools/dtcsites.py` finds by inline argument and whose reach is not shown by the walk. Claim table [PYAF2.tsv](./PYAF2.tsv) (ids
`PYAF2-v4-n`, `verified` = `follow-up`). Oracle rows: [oracle.tsv](./oracle.tsv), family `PYAF2`.
PYAF2 is not in the plan: not one of V2-R's six groups, not in D18's list, not in the 51-image corpus count.

Calibration bases (FACT, `8:DD0D-8:DD24` copies 8 words from 8:2062): Rf0 2060, Rf2 2336, Rf4 2518, Rf6 33FA,
Rf8 3F12, Rfa 53B4, Rfc 5C28, Rfe 86C8. RAM bases (FACT, `8:2523-8:2557`): R66 0x0280, R68 0x0380, R6A 0x0680,
R6C 0x0880, R6E 0x0980, R70 0x0A80, R72 0x1080, R74 0x1180, R76 0x1280, R78 0x1380, R7A 0x1480, R7C 0x1580,
R7E 0x1680, R80 0x1780. A word operand at an odd register address (R91, R93, R95) is the 0x100-0x1FF word
(as RZASA's "word R3B = 0x013A", GW §f.2), so word R93 (0x0192) and byte R93 (0x93) are different cells.

## 1. Interrupt shape: the RZASA design

PYAF2 has RZASA's interrupt design (FACT, vector walk): handlers in bank 0, `rombank 0; jump` stubs in banks 1,
8, 9, and the RZASA software-priority set.

| Prio | Handler | Raised by (FACT sites) |
|---|---|---|
| 0-7 | 0:4FA4, 4FAA, 4FB1, 4FB8, 4FBF, 4FC6, 4FCD, 4FD4 | 0-5: long-pulse injector opens, R87 = 0xA0 + n (`0:4B9A 55,a0,82,87`) written at `0:4BF5`/`0:4C01`. 6, 7: unmasked (0x12 = 0x00FF) but no command names channel 6 or 7 (channel = cylinder - 1, 6 cylinders; INFERENCE) |
| 17 | 0:6476 | gated: I/O mask bit 1 only when Rc6 bit 4 |
| 18 | 0:2409 | HSI FIFO; dispatch on changed and enabled pins |
| 30 | 0:251D | 0x96: boot `8:2335`, re-arm `0:2529` |
| 31 | 0:246A, ALT list [R7A+12] = 0x1492 | 0x97 at `0:3C4D`, list 0xB14E, only when byte 0x028E ([R66+E]) bit 7 is set (`0:3C2A-0:3C2E`) |
| 32 | 0:2485, list [R7A+14] | **never**: the bytes `b1 98 0d` occur nowhere in the image and the list word 0x1494 is only loaded by the handler (FACT) |
| 33 | 0:24A0, list [R7A+16] = 0x1496 | 0x99 at `0:28EF` (list 0xB154, when R48 bit 0, `0:28CD`), `1:CFB2`, `9:7395` |
| 34 | 0:24BB, list [R7A+18] = 0x1498 | 0x9A at `0:972F` (list 0xB158, on a change of the gear codes R28/R32/R33, `0:96F0-0:9709`) and `0:A76D` |
| 39 | 0:24D6 | 0x9F: boot `8:2567`, re-arm `0:2518` |
| others | bank-1 default stub 1:D51A (`f2 f3 f1`) | never unmasked |

Masks (FACT, block `8:239A-8:23CB`):
- HSI mask 0x0C = 0xC1 | 0x02, plus 0x50 if 1:5C02 ([Rfa+84E]) != 0 (00). The 0x02 is unconditional:
  `8:23A7 cmpb R0,1` compares the zero register with 1, never equal, so `orb R46,2` always runs. So HSI0, HSI1,
  HSI6, HSI7.
- 0x1A = 0; I/O mask 0x08 = 0x04, or 0x06 when Rc6 bit 4; HSO mask #1 0x12 = 0x00FF; mask #2 0x16 = 0x8040.
- The one-NOP window: 8:2453 loads word R95 = 0x87C0; the dispatcher writes 0x16 = R95, then `ei; nop; di`
  (`8:245F-8:2464`) and restores 0x8040: p31-p34 can only be taken on the NOP at 8:2463 (GW H10), as RZASA.
  Each p31-34 handler saves R22 to word [R7A+10] = 0x1490 and loads R22 from its list word, then `ret`s into
  the list (`0:2492-0:249F` for p32; the same shape for p31, p33, p34) (FACT).

**Tick (0:251D).** Auto re-arm at now + [Rea+56] with command 0x96 (`0:2524 47,ea,56,06,0e`, `0:2529`): the
base is the timer read inside that instruction, three instructions after entry. Rea is the table picked by
[Rf4+2] = 1:251A = 06 at `8:2366-8:2391`: 1:B2C8 (06), 1:B212 (04), the word before (02) and 1:B15C (anything
else). [1:B31E] = 250 ticks. The p39 period is [Rea+9E] (long index, `0:2512 47,eb,9e,00,06,0e`) = [1:B366] =
2000, re-armed at the end of the p39 body. The 1:B15C table holds 187 / 1500 and 1:B212 218 / 1750: the same
code gives 187, 218 or 250 ticks by this byte (FACT). Watchdog gate R96 (`0:252C djnz`), reloaded to 0xFF by the
dispatcher (`8:2447`, `8:245B`). Byte R93 +1 per entry (`0:25C9 17,93`, the only byte writer in the sweep),
**before** the loopback; the loopback LSO A = [1:9955] = 0xE4 until LSI A = [1:9957] = 0x64 (`0:25E3-0:2603`,
GW H1) runs only on entries where R93 bits 0 and 1 are both clear after the increment (`0:25CB`, `0:25DD`), so
every fourth tick (FACT).

**Crystal (corrected by the review fix, 2026-11-25).** 1:251A is the tick-table selector, a clock-rate choice
(INFERENCE, strong), not the cylinder count: every other read of it indexes a table that scales 18:21:24
(8:2297, 8:2D5C, 9:AB11; 1:A09C, 1:9980), and RUTH runs the same select with 02 on a V6 (PYAF2-rv-1). Its value
06 equals the cylinder count here, and the selected table matches NGIC's 24 MHz constants (first word 0x7A12,
tick 250, p39 2000). This note first called it the cylinder byte and cited the HLOS count (0x378E = 32.0 ms at
24 MHz) as support; XF-v4-9 shows the HLOS count proves no crystal (DNL0 and CBR2 fit neither rate), so that
argument is dropped. The crystal fitted is a host fact and stays UNKNOWN (PYAF2-17).

## 2. A/D

Same two-path routine as RUTH (FACT, `8:25FC-8:2678`, list 1:9990, command table 1:994C col 1 =
[1:2062] >> 1 = 1: start 0x40|ch, busy (A & 0xE0) == 0x40, done 0xC0|ch, data LSSI C:B; the start write is
the helper `8:2679` with two `shrw R0,9` delays).

| Path | Ch | RAM word | Role |
|---|---|---|---|
| int | 3 (x4) | 0x03A6, 0x03A8, 0x03AA, 0x03AC | not traced (four samples, as RUTH's TP) |
| int | 0, 1, 2, 5, 6, 7, 8, 9, C, F | 0x039E, 0x0374, 0x037C, 0x037E, 0x0156, 0x037A, 0x0158, 0x03A0, 0x0370, 0x0372 | not traced |
| ext | 4, 5, F, 8, 11, 9 | 0x0384, 0x038C, 0x0376, data-bank-1 0xF23C, 0x0378, 0x1102 | not traced |
| ext | **1** (outside the list) | 0x03A2 ([R68+22]) | `8:B0F7-8:B12F`: start 0x41 through 8:2679, the same busy and echo checks, C:B to [R68+22], then the transfer 1:2144 (`8:B133`, `call 2848`). The interrupt side re-reads with LSO A = [1:9958] = 0xE1 (`0:35BE`, `0:37F1`, `0:40D8`). INFERENCE: MAF, as RUTH's ext 1 |
| ext | **2, 3** (fast scan) | 0x052C + i, 0x050C + i | `0:2F8D-0:2FD1`: channel [1:A0A2 + i] = 02 02 03 03, same protocol. The internal-converter branch 0:2F67 is dead: `0:2F62 99,00,00` compares R0 with 0 and `je 2f8d` always takes the external path. INFERENCE: upstream HO2S, as RUTH |

Roles of the list channels are open (leads: the IAT/ECT range sites 9:26DB-9:2700 and 8:2F3B-8:2FA4 read their
inputs through 0x0BDE and [Rfe+2A]; the DTC helper is 0:DEB0 / 0:E13E / 0:E07A, record = inline word after the
call, code table 1:955C indexed by record - 0x900). External ch 8 lands in data-bank-1 RAM (the RZASA
0xF000-0xF4FF area), so the V2 bus model must keep data-bank-1 RAM for PYAF2 as for RZASA (D8). Two more
expander transactions read four bytes back (`8:2D24`: 0xE5, check LSI A & 0x7F = 0x65, data D:C:B; `8:2D6D`:
0xF5, check 0x75); their data is scaled by [1:9980 + 2 x cylinders] (`8:2D5C-8:2D65`) (FACT path; meaning
not traced). Knock: not located in this pass (lead: the P0325/P0330 record sites).

## 3. Injectors, spark, crank and cam

| Item | Value | Label | Evidence |
|---|---|---|---|
| Cylinders | 6 | FACT (cal) | spark events per cycle [Rfa+690] = 1:5A44 = 06 and the six-entry firing table 1:2521. 1:251A = 06 is the clock-rate selector, used as a table index at 8:2297, 8:2D5C and 9:AB11 (halved at the first and last), not a loop count (PYAF2-rv-1) |
| Firing order | 1-4-2-5-3-6 | FACT | 1:2521 = 01 04 02 05 03 06, repeated at 1:2527 |
| Injector channel | HSO0-5, channel = cylinder - 1 | FACT | `0:5059` reads the firing entry into R82, `0:5067 decw R82`, `0:5069` R84 = 2n; open `0:51D6 55,20,82,0d` (0x20+n, auto), close `0:5205 b0,82,0d` in slot 2n; long pulses 0xA0+n (T) `0:4B9A` |
| HSI0 event counter | Re9 +1 per HSI0 event (`0:3154 17,e9`), wrapped against [Rfa+690] = 6 (`0:315A`, `0:3164`) | FACT | so HSI0 is a per-cylinder-event (PIP-rate) input, not a tooth wheel: no 35/36 count appears on this path |
| Spark output | one pulse per event: set 0x29 (slot 0x15, `0:3742`), clear 0x09 (slot 0x17, `0:3777`) on HSO9; expander pin A (0x2A/0x0A) instead only when [Rfa+690] = 0x0A; 1:5A44 = 06, so HSO9 | FACT | `0:373D-0:3747`, `0:3772-0:377C`; start time R75, end R75 + [0xF2E8] (`0:3757`) |
| Expander message after the pulse | when R61 bit 1: LSO A = [1:9944+col], D = 0x0C, C = [0xF30D], B = [0xF30E], then checks LSI A & 0x7F and LSI D & 0x1F = 0x0C (`0:3782-0:37C5`, helper `0:3AF2`). R61 bit 1 is set only when the pair written at `0:3672`/`0:3677` differs from its previous copy 0xF30F/0xF310 (`0:367C-0:368D`), and both branches at `0:365C-0:366F` write the constants 0x14 / 0x0C | FACT | so it is a one-time set-up write, not a per-cylinder coil select (corrects the earlier draft) |
| HSI dispatch (0:2411-0:2467) | HSI6 -> 0:302B; HSI0 -> 0:3501; HSI7 -> 1:D2CF; HSI1 enabled but not dispatched here | FACT | `0:2433`, `0:2456`, `0:245C` |
| Roles | HSI0 PIP, HSI6 CMP/CID, HSI7 ignition feedback | INFERENCE (as RUTH and RZASA) | |
| Coil-primary codes | P0350-P0356 in 1:955C; records 0x0922 (P0350) and 0x0924 (P0351) are passed to the DTC helper at 9:986C-9:9875 and 9:9B43-9:9BBA | FACT (table, sites); INFERENCE (weak: the code base is anchored only by P0112/P0113 at records 0x0900/0x0902) | |
| **D18 verdict** | **one spark pulse per cylinder event to an ignition stage outside the 8065** (the same shape as RUTH): a PIP-rate HSI0, one HSO9 pulse per event, no per-coil HSO or expander output. Whether that stage is a separate module or a driver on the board is a host fact (UNKNOWN); the coil-primary codes with set sites say it reports per-coil faults back (INFERENCE, weak). For the emulator: no `EcmCoil`, a one-pulse ignition plant as RUTH's | FACT (outputs found), INFERENCE (no other coil output) | |

## 4. DUCE and HLOS

- HLOS count [Rfe+12] = [1:86DA] = **0x378E** after keys 0xED/0xCB (`0:2672-0:268A`, tick sub-task when R93 bit
  2 clear; `0:4868-0:487A`); at boot the count is first written 0xFFFF and the control 0x0F6A = 0x0041
  (`0:22A2-0:22CE`).
- **HLOS values (FACT, corrects the earlier draft's "no write found").** The block `8:DA14-8:DA41` is RUTH's
  8:E087 in another place: keys 0xED/0xCB before each word, R36 = table 8:DA44, R38 = 0x0F64, four loads.
  8:DA44 = 53 01 AA 00 00 00 00 10, so **0x0F64 HLOS ISC period = 0x0153, 0x0F66 HLOS ISC width = 0x00AA,
  0x0F68 HLOS injector width = 0x0000, 0x0F6C default output = 0x00** (the low byte of the fourth word, 0x1000).
  Entry 8:DA03 (sets R5F bit 2, so it always writes) is called at boot (`8:21F4 call da03`); entry 8:DA06 rewrites
  when byte 0x13 differs from [R76+F1] = 0x1371 or R5F bit 2 is set. So in HLOS PYAF2 holds the idle-air output at
  about 50 % (0x00AA / 0x0153) and gives no injector pulse (width 0) (INFERENCE from the DUCE register roles of
  faults.md:492; the ROM writes the numbers).
- DCO periods [8:D9C8 + 2n] - 1 (`8:D9D8-8:DA02`, the entry for DCO1 at 8:D9CA is skipped, `8:D9E0`): DCO0 0x08AC,
  DCO2 0xAD9A, DCO3 0x2B65, DCO4 0x2B65, DCO5 0x0AD8, DCO6-7 0; widths from word 0x1272 + 2n (`0:26A2-0:26C0`).
- DCO1 is a variable-frequency 50 % output: `8:7785-8:77B9` sets period = R6 x Rc / R50 and width =
  period / 2 straight into 0x0F44/0x0F46 (0xFF period, width 0 when the divide overflows). INFERENCE: a
  speed or tach output.

## 5. PATS: the RZASA direct-transceiver design

- The DTC table 1:955C holds RZASA's eight PATS B-codes at records 0x0A0C-0x0A1A: B2103, B1681, B1600,
  B1602, B1601, B1213, B1342, B2431 (FACT), and no P1260.
- The link routine at 0:2140-0:2260 bit-bangs the transceiver as CBR2's 0:21B6 does: TX on HSO 0x2A/0x0A
  (expander pin A; `0:2151`, `0:2237`, `0:23A9`, `0:23FA`), RX on bit 1 of 0x0C8C (`0:2177-0:217C`) (FACT).
- Record set sites (FACT, `tools/dtcsites.py PYAF2 955c ...`): the PATS task at 0:B09B (gate: data-bank-1 byte
  0xF37B bit 4, `0:B09C-0:B0A1`) sets B2431, B1342, B1213, B1600, B1601, B1602 through 0:DEB0 at 0:B0B5-0:B127
  from the state bytes 0xF398-0xF39A and 0xF35C-0xF35D; 0:A8CC-0:A8E5 and 0:BA98-0:BAB1 clear the same six
  through 0:E07A; B2103 is set at 9:D7F0 and 9:64AD.
- **Not found:** the immobilised flag and the cut. RZASA's SET/CLEAR helper shape (`orb ..,80` on [base+90] with
  `an2b R54,fe`, CBR2 1:B787) does not occur in PYAF2, and the injector event routine 0:5033-0:5210 has no
  bit test that diverts to the close-at-now+4 path 0:4D8E-0:4D9B except the width checks. So routes (b) and (c)
  are open. Leads: the readers of 0xF395-0xF39A outside 0:B09B; the writers of R54 bit 0 (`9:98B8-9:98C8`, a
  three-state R92 = 0 / 1 / 0xFF block with R54 bit 0, the closest RZASA-like shape found); the PIP handler
  0:3501's early exits (`0:3501-0:3513`) as NGIC9's R9E.b6 test.

## 6. KAM (V4-R item 1, if V2-R leaves it open)

Boot clears (FACT, `8:2145-8:219E`, helper `8:2414` clears [R30, R2E) with a kick per byte): 0x0034 to the
stack, 0x0366-0x05ED, 0x1000-0x179D, 0x0710-0x071F, 0x0728-0x073D, 0x0746-0x074B, 0x0600-0x06EB, 0x0D00-0x0EC3
and data-bank-1 0xF000-0xF403. Not cleared: 0x05EE-0x05FF, 0x06EC-0x070F, 0x0720-0x0727, 0x073E-0x0745,
0x074C-0x0BFF (less the 0x0C00 window), 0x0EC4-0x0EFF, 0x179E-0x1EFF and 0xF404-0xF4FF. The KAM range is
inside those (INFERENCE); the signature check that would bound it (RUTH's task 1) was not traced here.

## 7. Open (ROM-decided, with leads)

- A/D roles of the list channels; knock; HSI1's use.
- The immobilised flag and the cut (§5 leads).
- The writers of byte 0x028E bit 7 (p31 gate; read at 0:3BB9, 0:3C2A, 0:3D7B, 9:A271; the only byte store on
  [R66+C/E] in the sweep is 9:AA86 `stb R46,[R66+c]`, to 0x028C). The gates of p33 at 1:CFB2 and 9:7395.
- p31, p33 and p34: their counts are not asserted in oracle.tsv until those gates are traced.
- The spark pulse width word 0xF2E8 (writer not traced), so whether the HSO9 pulse is SAW-coded.

## Plan deltas

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| §1.3 corpus, V2-R, D18, V4-R item 2 | 51 banked images, 14 groups; V2-R's six groups; D18's family list | add PYAF2 (one image, its own group): V2-R oracle rows (oracle.tsv here), V2h's verdict, V4-R item 2 | PYAF2-v4-1 to -8 |
| V2a (D8 windows) | data-bank-1 RAM for RZASA | also for PYAF2 (ext A/D ch 8 writes 0xF23C; spark data at 0xF2E6-0xF30E; PATS state 0xF35C-0xF39A; the boot clears 0xF000-0xF403) | PYAF2-v4-12, -16, -28 |
| V2d / K9 | crystal per family | PYAF2's tick table is selected by the clock-rate selector 1:251A = 06 (not the cylinder byte); 250 ticks, the 24 MHz-shaped table (INFERENCE); the HLOS count is not evidence (XF-v4-9); the crystal fitted stays a settable, logged host value | PYAF2-v4-5, PYAF2-rv-1; XF-v4-9 |
| V4e | HLOS values per image | PYAF2: count 0x378E, ISC period 0x0153, ISC width 0x00AA, INJ PW 0, default output 0, control 0x0041 at boot | PYAF2-v4-20, -21 |
| V4c / D18 | EcmCoil only if a family drives its own coils | PYAF2 is a one-pulse family like RUTH (PIP-rate HSI0, one HSO9 pulse per event): no EcmCoil. D18's question "integrated or external module" is a host fact for both; the ROM-decided answer is "one pulse per event" | PYAF2-v4-15, -17, -18 |
| V2b / oracle | p31-34 per family | PYAF2 arms p31, p33, p34 (sites §1) and never p32 | PYAF2-v4-6, -7 |
