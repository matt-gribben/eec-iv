# Which strategies can run on which module

**Status:** 2026-11-21. Research only; no emulator source was changed. This page joins two
catalogues:

- **Strategy side:** this folder's driver demand per strategy ([README.md](./README.md),
  [hw-requirements.tsv](./hw-requirements.tsv)), plus the what-if runs in
  [`runs/whatif/`](./runs/whatif/) (section 6).
- **Module side:** the board catalogue on branch `hw-boards` at commit `19dd694`,
  `research/05-hardware-io/boards/eec-iv/` (README.md, families.md, rom-demand.md,
  hardware-codes.tsv) and `boards/eec-v/`. Both branches are now merged (main `a7afb11`, `fb7120a`),
  so the catalogue is at [`../../05-hardware-io/boards/`](../../05-hardware-io/boards/eec-iv/README.md).
  Paths to it below are given as text, as written before the merge. "Boards limit n" means row n of the limits table in the
  boards `eec-iv/README.md`.

**Labels**, as in the corpus: **FACT** (a run, the code or a cited source), **INFERENCE**,
**UNKNOWN** (with what would settle it), **CONFLICT**. A pairing is FACT only where Ford shipped
it (hardware-codes.tsv). Every other pairing is INFERENCE and names the limit that decides it.
What the ROM decides was run or traced; only board population, part numbers and wiring stay
UNKNOWN.

## 1. Short answers

### Can a 4-cylinder module run a 6-cylinder strategy?

**Yes, for two pairings. Each needs a hardware change, and the change differs.**

1. **A bank-fire 4-cylinder board (EFI-MA39C, the C1A1/D1L1 Mustang 2.3 module; EFI-MA35C, the
   M0M2 Ranger 2.3 module) running ANY1 (EDIS-6) or X1L (V6).**
   - **The ROM side matches pin for pin.** FACT (runs, section 3): ANY1 and X1L drive a subset of
     the outputs C1A1 and M0M2 drive, on the same HSO, LSO and port bits:
     - ignition on HSO5;
     - injector banks on HSO6 and HSO7;
     - PWM on HSO2 and HSO8;
     - on/off on HSO9, LSO7 and 0x092F bit 5.

     They read a subset of the same HSI lines and the same A/D channels. They need the same
     companion chip (an 81C62: the 0x092F port, plus a CART for 19200-baud DCL) and the same
     15 MHz crystal.
   - **What has to change:**
     - **Injector stage load.** Each bank stage drives three injectors instead of two. The
       corpus gives no injector resistance and leaves the driver type open ("Peak-and-hold vs
       saturated driver IC part numbers vary by module generation", 05-hardware-io
       technical-notes.md §5.1, UNKNOWN). An illustration only, with a resistance that is not
       from the corpus: three 15 Ω injectors in parallel draw about 2.8 A at 14 V, two draw
       about 1.9 A. If the stage is an MC3484-class part (boards custom-ics.md, INFERENCE), the
       datasheet ratings are 2.4 A (S2) and 4.0 A (S4). Which part an EFI-MA board carries, and
       the engine's injector resistance, are UNKNOWN.
     - **Program store.** ANY1 checksums 48 KB (0x2000-0xDFFF) and X1L 40 KB. FACT (boards
       rom-demand.md §5). C1A1 also checksums 48 KB, so an EFI-MA39C board holds a 48 KB image
       (INFERENCE). M0M2's range was not found, so the EFI-MA35C store is UNKNOWN. A J3 emulator
       avoids the question.
     - **Ignition (calibration, not hardware).** ANY1 is EDIS-6 native: it sends SAW on HSO5,
       the pin a TFI strategy uses for SPOUT. X1L sends SAW on HSO5 once its type byte 0xAFEA is
       set to 4 (FACT, run, section 6).
   - **What does not change:**
     - **Connector pins.** Bank fire uses pins 58 and 59 at every cylinder count (FACT: E7
       drawing and Cloud's A9L table, boards README "What is common"). Injectors 5 and 6 join
       the bank wires in the harness, so the module needs no extra pins.
     - **Coil drive.** The EDIS module drives the coils. The EEC sends one SAW line at any
       cylinder count (FACT: every SAW strategy here uses one HSO pin).
2. **The 4-cylinder SEFI DUCE board (SMD-490, Escort RS Cosworth, GHAJ0/ANTI) running VET1
   (EDIS-6 SEFI, the SMD-331 Explorer 4.0 module).**
   - **The ROM side matches** (FACT, runs):
     - SAW on HSO8 in both;
     - an 81C65 DUCE in both, with DUCE output 0 as the PWM;
     - LSO5, 6 and 7;
     - 15 MHz and a 48 KB store in both;
     - VET1's HSI lines (0, 5, 6, 7) and A/D channels are a subset of ANTI's.
   - **What has to change:**
     - **Injector drivers.** VET1 fires injectors on HSO 0-5; ANTI on HSO 0-3. Two more injector
       drivers are needed, behind HSO4 and HSO5, plus two connector pins for injectors 5 and 6.
       Whether the SMD-490 board has pads for them is UNKNOWN (boards README).
     - **HSO6.** ANTI uses HSO6 as a 40 Hz output and VET1 does not, so that driver idles.

**No, for these pairings** (INFERENCE from FACT on both sides):

- **A bank-fire OCP strategy (ANY1, X1L) on the SMD-490 board:**
  - The 81C65 has no 0x092F port. ANY1 never feeds the HLOS count, so the board enters HLOS
    within about 236 ms at 15 MHz (boards limit 5).
  - ANY1 sends SAW on HSO5, which on that board is not the ignition stage (limit 2).
- **A DUCE strategy (VET1, CZAW0, GHAJ0) on an EFI-MA board:**
  - It fuels on HSO 0-5 or 0-3, but the board has stages on HSO6 and HSO7 only (limit 3).
  - Its spark is on HSO8, where the board has a PWM stage (limit 2).
  - DUCE output 0, the idle valve, never reaches a pin (limit 5).

**Ford built 4- and 6-cylinder modules from one design** (FACT as listed, except where marked):

- xanthe gives **EFI-SD202** for the Sierra/Scorpio 2.9 (0GGA, 0GHB) and for the Escort RS2000
  (1AGB, FALL). The list itself says it "can contain some errors", and its engine cell for the
  RS2000 rows is blank. That the 2.9 is a V6 and the RS2000 a four is INFERENCE (general
  knowledge), so this pairing of a 4- and a 6-cylinder engine is INFERENCE.
- **SMD-586** is listed for four-cylinder and V6 Mondeos (boards eec-v README §4.4; that box may
  be EEC-V).
- Within one strategy, the cylinder count is calibration in CBAZ0 (P5X0 6 / HUG2 8), GSALC
  (W1M 6 / E1X 8) and GSALI (M2Y 6 / X2P 8). FACT (runs).

None of the 2.9 or RS2000 images is in the corpus, so what those strategies drive is not known
here. A dump of 0GHB and 1AGB would settle it.

### EDIS-6 (the owner's engine) and EDIS-4 engines: best strategy and module pairings

| Engine | First choice | Module | Why | Alternatives |
|---|---|---|---|---|
| **EDIS-6, bank-fire injection** | **ANY1** (8 calibrations; native EDIS-6, type byte 0xD712 = 4) | its own module ('93-94 Explorer/Ranger 4.0, FACT: strategy-catalog.md and the 58665f2f ledger; hardware code UNKNOWN), or an EFI-MA39C or EFI-MA35G board | Needs only two injector stages. SAW on HSO5, the SPOUT pin. 15 MHz, an 81C62 and 48 KB. The owner's chosen E4 engine profile | **X1L** with type byte 0xAFEA = 4 (FACT, run: SAW on HSO5) on its own EFI-MA35G (40 KB) |
| **EDIS-6, sequential injection** | **VET1** (native EDIS-6, SEFI on HSO 0-5, no BP input) | SMD-331, its own module (FACT, S7) | 15 MHz, DUCE, 48 KB. MAF on A/D 6. Needs six injector stages | **CZAW0 T4J1** (SAW always, 15 MHz, 56 KB; module code UNKNOWN). **GSALI M2Y** with type byte 0xC862 = 4 (FACT, run: SAW on HSO8) on SMO-101 (81C62). **GURE** with guard byte 0x920F set (FACT, run: SAW on HSO5) on SFI-MA13 |
| **EDIS-4, sequential injection** | **GHAJ0/ANTI** (native EDIS-4, SEFI on HSO 0-3) | SMD-490 or SMD-190, its own module (xanthe, "GHAJ0??") | 15 MHz, DUCE, 48 KB. Needs a BP-type frequency on HSI2 to fuel, and MAF on A/D 6 | none among the public images |
| **EDIS-4, bank-fire injection** | **C1A1** with type byte 0xD6D8 = 4 | EFI-MA39C, its own module (FACT) | FACT, run: SAW on HSO5, 1284 / 1039 / 785 µs at 800 / 2500 / 4500 rpm. Two bank stages, 15 MHz, 81C62, 48 KB | **M0M2** with type byte 0xAF30 = 4 (FACT, run: SAW 1541 / 1066 / 770 µs) on EFI-MA35C |

- **What the table does not settle.** Fuel, spark and idle calibration for an engine the image
  was not built for is calibration work. It is outside this page.
- **ANY1 on an EDIS-4 engine.** FACT (run): setting ANY1's PIPsC byte 0xD71F to 4 does not make it
  a 4-cylinder strategy. At 2 PIPs/rev its banks still fire on every 3rd PIP, and not at all while
  cranking. Its SAW is sent on every PIP. The injection cadence comes from somewhere other than
  PIPsC (ROM-decided; not traced here). C1A1 or M0M2 (above) are the EDIS-4 bank-fire candidates.
- **The EMA-100 (BOA Cosworth) module.** Its chips, crystal, companion chip and driver count are
  UNKNOWN: there is no photo and no image (boards families.md §I). A photo of an opened EMA-100,
  and a J3 read of 1GAA, 1GAB or BABY, would place it in the table above.

## 2. The join: strategy groups against module families

Strategy groups are formed by what the ROM demands of the board: the injector channel map, the
ignition pin, the companion chip and the crystal (FACT, runs and boards rom-demand.md §1-3).

Module families are the boards families.md families A-I (its family J, the 1996 F-350, is folded
into E here):

| Family | Boards | Crystal | Companion chip | Injector stages | Map |
|---|---|---|---|---|---|
| A | first generation | 12 or 15 MHz | first-generation memories | 1-2 channels | — |
| B | DA1 | 12 MHz | 81C61 | 8 | GUFB map |
| C | the E7 drawing | 12 MHz | 81C61-type | 2 banks | — |
| D | SFI-MA | 15 MHz | 81C61 | 8, or 6 on SFI-MA13 | GUFB map |
| E | EFI trucks | 12 MHz (1990), 15 MHz (1992+) | 81C61, then 81C62 | 2 banks | — |
| F | EFI-MA | 15 MHz | 81C61/62 | 2 banks | — |
| G | SMO/SMD-112 | 15 MHz | 81C61/62 | 6 or 8 | 0-7 map |
| H | late DUCE | 15 or 18 MHz | 81C65 | 6 or 8 | 0-7 map |
| I | European | — | GHAJ0: 81C65 | GHAJ0: 4 SEFI channels | — |

Most board-side crystal and chip entries come from the ROMs Ford fitted to them (INFERENCE for
the board); the exceptions are the photographed boards.

**Verdict codes:**

| Code | Meaning | Label |
|---|---|---|
| **shipped** | Ford paired them (hardware-codes.tsv) | FACT |
| **fits** | every ROM-side limit matches; the board difference is at most stage load or pads | INFERENCE |
| **+n inj** | n more injector stages and connector pins needed | INFERENCE |
| **xtal** | crystal mismatch, every CPU-timed quantity off by 1.2 or 1.25 (boards limit 4) | INFERENCE |
| **map** | channel-to-stage wiring differs (limit 2) | INFERENCE |
| **chip** | companion chip differs (limit 5) | INFERENCE |
| **store** | image larger than the board's store (limit 8) | INFERENCE |
| **no** | several limits fail | INFERENCE |

Columns: A first generation; B DA1 (12 MHz, GUFB map, 81C61); C the E7 board (12 MHz, 2 banks);
D SFI-MA (15 MHz, GUFB map, 8 or 6 stages); E trucks (1990 board 12 MHz, 1992+ boards 15 MHz;
2 banks); F EFI-MA (15 MHz, 2 banks); G SMO-101 (15 MHz, 0-7 map, OCP); H late DUCE (15 or 18 MHz,
0-7 map); I SMD-490 (15 MHz, 4 SEFI, DUCE). One more code is used: **close**, meaning every
ROM-side limit matches except one output stage whose presence on that board is UNKNOWN (named in
the cell).

| Strategy group (cyl; MHz) | Ignition; injectors; chip | A | B | C | D | E | F | G | H | I |
|---|---|---|---|---|---|---|---|---|---|---|
| GUFB, GUF1, GUFA (8; 15) | SPOUT HSO5 (SAW dormant); GUFB map 0-4, 6-8; OCP | no | xtal | xtal, +6 inj | **shipped** SFI-MA12/12A | +6 inj, map (HSO8) | +6 inj, map (HSO2, HSO8 are PWM stages) | map | chip, map | no |
| DC, LUX0, VP1 (8; 12) | SPOUT HSO5; GUFB map; OCP | no | **shipped** (LUX0 on the DA1 module); DC, VP1 fit | +6 inj | xtal | 1990: +6 inj | xtal, +6 inj, map | xtal, map | no | no |
| GURE (6; 15) | SPOUT HSO5 (SAW by guard); GUFB map 0-2, 4, 6, 7; OCP | no | xtal | xtal, +4 inj | **shipped** SFI-MA13; fits SFI-MA12 | +4 inj, map | +4 inj, map | map | chip, map | no |
| GSALC, GSALI (6/8; 15) | SPOUT HSO8 (SAW by type ≥ 4); 0-7 map; OCP | no | xtal, map | xtal, map | map (an injector on the SPOUT stage) | map | map | **shipped** SMO-101 | chip | chip |
| CBAZA, AHACA, AHACB, CZAJL (8; 15/18) | SPOUT or SAW HSO8; 0-7 map; DUCE | no | chip | chip | chip, map | chip | chip | chip | **shipped** (CBAZA = SMD-333); 18 MHz builds: xtal on a 15 MHz board | +4 inj, store (56 KB) |
| CBAZ0 P5X0, CZAW0, VET1 (6; 15/18) | SPOUT or SAW HSO8; 0-5; DUCE | no | chip | chip | chip, map | chip | chip | chip | **shipped** (VET1 = SMD-331); on an 8-cylinder board with a V6 harness: fits (the stages behind HSO6/HSO7 have no injector; P5X0 and CZAW0 switch those pins as on/off levels) | VET1: **+2 inj**; T4J1, P5X0: +2 inj, store; W4D2: also xtal |
| GHAJ0 (4; 15) | SAW HSO8; 0-3; DUCE | no | chip | chip | chip, map | chip | chip | chip | 6-cylinder boards: fits; 8-cylinder boards: map (the 40 Hz HSO6 output lands on an injector stage) | **shipped** SMD-490 |
| ANY1, X1L (6; 15) | SAW or SPOUT HSO5; banks 6, 7; OCP | no | xtal, map | xtal | map (the HSO2 and HSO8 PWMs land on injector stages) | 1992+: close (HSO2 stage) | X1L **shipped** EFI-MA35G; ANY1 **fits** (section 3) | map | chip, map | chip, map |
| M0M2, C1A1 (4; 15) | SPOUT HSO5 (SAW by type ≥ 4); banks 6, 7; OCP | no | xtal, map | xtal | map | 1992+: close (HSO2 stage) | **shipped** EFI-MA35C, EFI-MA39C | map | chip, map | chip, map |
| LHBL0/1/2, ELK1, BAN1, A1C, SUB2, JOY0 (6-8; 15) | SPOUT HSO5; banks 6, 7; OCP, serial output expander on 0x092F bits 2-3 (not JOY0, ELK1) | no | xtal, map | xtal | map (HSO3, HSO4, HSO8 land on injector stages) | **shipped** (JOY0 = EFI-SD42); 1990 board: xtal | close (the serial expander; HSO3/HSO4 stages) | map | chip, map | chip, map |
| 300M, 91DA, 93DA (6-8; 15) | SPOUT HSO5; banks 6, 7 (+HSO2); OCP | no | xtal, map | xtal | map | 1992+: close (HSO2 stage) | close (HSO2 is a PWM stage on EFI-MA; here it carries an engine-synchronous pulse) | map | chip, map | chip, map |
| L2L, 87DA, 90DA, 0DDB (6-8; 12) | SPOUT HSO5; banks 6, 7 (+HSO2); OCP | no | map | close (HSO2 stage) | xtal, map | 1990 board: close (HSO2 stage) | xtal | xtal, map | chip, map | no |
| T23A (4 by INFERENCE; 15), aa (6; 15) | SPOUT HSO5; ch6 alone (T23A) or banks 6, 7 (aa); first-generation memories | **shipped** (PK1 = EFI-TC5, FACT; aa on EFI-VM110 if aa.bin is catch code AA, INFERENCE) | no | no | no | no | no | no | no | no |
| T23B, LA3, LA, LB2, 8SD (4; 12) | SPOUT HSO5; ch6 alone, or banks 6, 7 (8SD); first-generation memories | **shipped** (8SD on EFI-SD8A, boards rom-demand.md §1) | no | no | no | no | no | no | no | no |

**Notes on the table:**

- **Bank-fire strategies on an SFI-MA board (family D) are "map", not "fits".** Their PWM and
  on/off pins (HSO2, HSO8, and HSO3/HSO4 in the LHBL family) land on that board's injector stages
  (A9L INJ6, INJ8, INJ7, INJ5), and the stages behind HSO6 and HSO7 are single-injector drivers
  (A9L INJ1, INJ2), not bank drivers. INFERENCE.
- **First-generation strategies ("no" everywhere but A).** They use no 0x09xx window and RAM in
  pages 01-02 and 08/0B only (boards rom-demand.md §3). A later 81C61/62/65 board maps different
  memory there. INFERENCE: they need first-generation memories.
- **The 18 MHz builds** (CBAZ0 HUG2, CZAW0 W4D2, CZAJL DZA1) need an 18 MHz board, or they run
  1.2× fast. Which family-H boards carry 18 MHz is UNKNOWN.
- **The program store.** Of the strategies above, CBAZA, CBAZ0, CZAW0, CZAJL and AHACB need 56 KB.
  Every pairing with a board whose own strategy checksums less is also "store". A J3 emulator
  bypasses it.

## 3. Evidence for pairing 1: the bank-fire 6-cylinder strategy on a 4-cylinder EFI-MA board

FACT, base runs (hw-requirements.tsv, `drivers_*`, `hsi_mask_lines`, `ad_channels`,
`windows_0900_0fff`, `dcl_catalogue`):

| | C1A1 (4) | M0M2 (4) | ANY1 (6) | X1L (6) |
|---|---|---|---|---|
| Hardware code | EFI-MA39C (FACT) | EFI-MA35C (FACT) | UNKNOWN | EFI-MA35G (FACT) |
| Ignition | SPOUT HSO5 | SPOUT HSO5 | **SAW HSO5** | SPOUT HSO5 |
| Injectors | HSO6, HSO7 (alternating) | HSO6, HSO7 (alternating) | HSO6, HSO7 (together) | HSO6, HSO7 (together) |
| PWM / pulse | HSO2, HSO8 | HSO2, HSO8 | HSO2, HSO8 | HSO2, HSO8 |
| On/off | HSO0, HSO9, LSO0, LSO7, 092F.5 | HSO0, HSO9, LSO7, 092F.5 | HSO9, LSO7, 092F.5 | HSO9, LSO7, 092F.5 |
| HSI mask lines | 0, 2, 5, 6, 7 | 0, 2, 5, 7 | 0, 2, 5, 7 | 0, 2, 5, 7 |
| A/D converted | 1-4, 6-12, 15 | same | same | same |
| 0x0900 window | CART, 092F/0930 | same | same | same |
| DCL | 19200 | 19200 | 19200 | 19200 |
| Crystal | 15 MHz | 15 MHz | 15 MHz | 15 MHz |
| Store checked | 48 KB | not found | 48 KB | 40 KB |

- **The four are one code family.** FACT: hw-requirements README item 5 (the same 0x092F
  routine) and ignition-by-strategy.md table B. They share the ignition-type byte; ANY1's is 4,
  the others' 1-2.
- **What a 4-cylinder EFI-MA board lacks for ANY1 or X1L: nothing the ROM asks for.** That every
  driver the ROM uses is populated on a given board is INFERENCE from C1A1 and M0M2 using the same
  ones.
- **What a V6 asks of the board that a four does not:**
  - three injectors per bank stage (stage current, section 1);
  - for ANY1, a 48 KB store;
  - for EDIS, the EDIS module on the PIP, SAW and IDM lines.
- **The pins on the E7 drawing** (a bank-fire board, FACT, boards
  schematic-xsk-e7rf-3458.md): PIP pin 56 → HSI0, SPOUT pin 36 ← HSO5, IDM pin 4, banks 58/59 ←
  HSO6/HSO7. INFERENCE: the same on EFI-MA boards. That no EFI-MA board has been photographed is
  the board UNKNOWN.
- **Family resemblance.** EFI-MA35C (M0M2) and EFI-MA35G (X1L) are sibling codes. INFERENCE: one
  PCB populated two ways, by analogy with the FACT cases EFI-SD20/24/30/34 on PCB 84D40512M02 and
  SFI-MA12/12A/13/15 on 84D04346M02. That would make the 4-to-6 step on that PCB a population
  change Ford itself made. It is UNKNOWN until an EFI-MA35 board is photographed.

## 4. Evidence for pairing 2: a 6-cylinder SEFI DUCE strategy on the 4-cylinder SMD-490 board

FACT, base runs:

| | GHAJ0/ANTI (4) | VET1 (6) | CZAW0 T4J1 (6) | CBAZ0 P5X0 (6) |
|---|---|---|---|---|
| Hardware code | SMD-490 (xanthe, "GHAJ0??") | SMD-331 (S7) | UNKNOWN | UNKNOWN |
| Ignition | SAW HSO8 | SAW HSO8 | SAW HSO8 | SPOUT HSO8 |
| Injectors | HSO 0-3 | HSO 0-5 | HSO 0-5 | HSO 0-5 |
| PWM / pulse | HSO6 (40 Hz), DCO0 | DCO0 | HSO9, DCO0 | DCO0, VFS |
| On/off | LSO5, LSO6, LSO7, DCO3 | LSO5, LSO6, LSO7 | HSO6, LSO4-7, DCO3 | HSO6, HSO7, LSO1, LSO5-7 |
| HSI mask lines | 0, 2, 5, 6, 7 | 0, 5, 6, 7 | 0-3, 5-7 | 0, 2, 3, 5, 7 |
| A/D converted | 1-4, 6-12, 15 | same | 0-12, 15 | 0-12, 15 |
| Crystal, store | 15 MHz, 48 KB | 15 MHz, 48 KB | 15 MHz, 56 KB | 15 MHz, 56 KB |

- **VET1 is the closest.** Its only demand beyond ANTI's is injector stages on HSO4 and HSO5.
- **T4J1 and P5X0** also need a 56 KB store and outputs ANTI does not use: LSO4, HSO9, the VFS
  port, and A/D 0 and 5.
- **Whether the SMD-490 has pads for injectors 5-8** is the boards catalogue's open question
  (boards README "Still UNKNOWN"). Its answer decides this pairing. It is settled by a
  component-side photo of an SMD-190 or SMD-490, plus continuity from HSO4 and HSO5 (CPU pins 9
  and 8) to the driver pads.

## 5. EDIS takes the coil drive off the EEC

- **Every SAW strategy here sends SAW on one HSO pin, at 4, 6 and 8 cylinders** (FACT: GHAJ0 HSO8,
  ANY1 HSO5, VET1, CZAW0 and CZAJL HSO8). The EDIS module drives the 2, 3 or 4 coils.
- So for EDIS the cylinder count does not change the EEC's ignition hardware. It changes only:
  - the PIP rate the EDIS module sends (2, 3 or 4 per revolution), which the strategy must
    match. That is calibration: PIPsC 0xD71F in ANY1, 0xCF4A in ANTI, 0xCA12 in VET1. FACT,
    edis-native README §1.3.
  - the injector stage count or load (sections 3-4).
- **The EEC pins for PIP, SAW and IDM are the TFI pins.** Same HSO and HSI lines, FACT. That they
  reach the same connector pins (56, 36, 4) is INFERENCE, from the E7 drawing and the shared HSO
  map.
- **EEC-V.** The boards catalogue's EEC-V README §4.5 reaches the same conclusion for 104-pin
  boards (INFERENCE there): an external-EDIS board needs only PIP in and SAW out at any count.
  Integrated-ignition boards are different hardware.

## 6. What-if runs (FACT; patched copies in the scratch area only, never in the repo)

`hwscan one <patched image> <PIPs/rev> 1.0`, base run only. Reports are in
[`runs/whatif/`](./runs/whatif/). Widths are at crank / 800 / 2500 / 4500 rpm.

| Image | Patch | PIPs/rev | Result |
|---|---|---|---|
| X1L | type byte 0xAFEA 1 → 4 | 3 | SAW on HSO5: 1284 / 1284 / 862 / 727 µs. Injectors unchanged on HSO6/HSO7 |
| C1A1 | type byte 0xD6D8 2 → 4 | 2 | SAW on HSO5: 1285 / 1284 / 1039 / 785 µs (ignition-by-strategy.md already lists this flip as tested) |
| M0M2 | type byte 0xAF30 2 → 4 | 2 | SAW on HSO5: 1284 / 1541 / 1066 / 770 µs (also already tested) |
| GSALI M2Y | type byte 0xC862 3 → 4 | 3 | SAW on HSO8: 1284 / 1027 / 643 / 324 µs. HSO9 narrow pulse unchanged |
| GURE C0S | guard byte 0x920F 0 → 1 | 3 | SAW on HSO5: none at crank, 1336 / 638 / 396 µs |
| ANY1 | PIPsC 0xD71F 6 → 4 | 2 | SAW on every PIP (1231 / 1072 / 675 µs), but the banks fire on every 3rd PIP and not while cranking: PIPsC alone does not make ANY1 a 4-cylinder strategy |

- **The type-byte results agree with edis-native's "≥ 4" rule** (README §1.1). They are the
  first runs of it on X1L and GSALI.
- **Addresses** are CPU addresses (file offset + 0x2000), as in ignition-by-strategy.md.

## 7. Where the two catalogues disagree

- **LHBL0 injector channels.** The hw-requirements runs saw HSO6 alone. The boards catalogue
  (rom-demand.md §2) found ch6 and ch7 bank descriptors, and a fire-pattern word that skips the
  ch7 slots on the bench. Resolved in favour of the code: 2 injector drivers (hw-requirements
  README item 3).
- **HSI5 and HSI6.**
  - The E7 board wires VSS to HSI5 and BOO to HSI6 (FACT, drawing).
  - A9L's code reads CID on HSI5 and VSS on HSI6 (FACT, GUFB ledger).
  - edis-native puts VSS on HSI5 in the EDIS/DUCE groups (INFERENCE).

  So HSI5 is VSS on the one bank-fire truck board drawn, and on the EDIS groups by handler shape.
  A9L is the odd one out. INFERENCE: a GUFB-map strategy on a truck-style board reads VSS as CID
  and the reverse (boards limit 7). For ANY1 on an EFI-MA board the lines agree with C1A1's use,
  since they are the same code family.
- **"8 drivers on SFI-MA12."** The boards README now labels it INFERENCE (from A9L's 8 channels
  and the A9P clamp positions). No source states it.
- **HSO6/HSO7 in the 6-cylinder DUCE images.** The boards rom-demand.md §2 says CBAZ0 P5X0 and
  CZAW0 command ch6 and ch7 low on every tick (0 sets, about 1,800 clears in its 4 s run at 3
  PIPs/rev). The hw-requirements base runs show HSO6 (and HSO7 in P5X0) held high at key-on and
  crank, and P5X0 pulsing them once a second at 4500 rpm. The drives differ (the boards run has no
  key-on phase and stays at 1500 rpm), so both can hold. For a board, the two pins are on/off
  levels, not injectors.
- **91DA and 93DA.** The boards catalogue (rom-demand.md §2, "Bank fire; no fuel or spark on the
  bench") leaves why they ignore PIP as a partial trace. The hw-requirements HSI7 trace settles
  it: a code receiver gates PIP, and with the code sent they fire SPOUT on HSO5 and injectors on
  HSO 2, 6 and 7 (hw-requirements README item 8).
- **Bank-fire patterns.** The boards rom-demand.md §2 groups L2L and 87DA/90DA with "bank fire, 2
  channels". The hw-requirements runs call L2L "grouped" (each channel once per 8 PIPs) and
  87DA/90DA "mixed" (HSO2 once per revolution, HSO6/7 once per cycle). Both are true at their
  level. For a board, all need stages on HSO6 and HSO7; 87DA and 90DA also need one on HSO2.

## 8. Still UNKNOWN (board side) and what would settle it

| Question | What would settle it |
|---|---|
| Which injector driver part sits on EFI-MA35C/35G/39C boards, and its current rating (three injectors per bank on a V6) | a component-side photo of an EFI-MA39C and an EFI-MA35G board, with the driver marking legible; the full MC3484 datasheet suffix list |
| Is EFI-MA35C/35G one PCB populated two ways? | PCB numbers from both boards |
| Program store on an EFI-MA35C (M0M2) board (M0M2's checksum range was not found) | the board's EPROM marking, or a J3 read of its size |
| ANY1's own module: hardware code and board | a label photo of a 1993-94 Ranger or Explorer 4.0 module with catch code ANY1 or a sibling |
| Pads for injectors 5 and 6 on SMD-190/490 | a component-side photo, plus continuity from HSO4/HSO5 |
| Connector pins for injectors 5 and 6 on the SMD-490's 60-pin connector | an Escort RS Cosworth EVTM page, or the connector itself |
| What the 2.9 V6 and RS2000 strategies on EFI-SD202 drive | images of 0GHB and 1AGB (or FALL) |
| EMA-100 contents | an opened EMA-100 photo and a J3 read of 1GAA/1GAB/BABY |
| Which family-H boards carry an 18 MHz crystal | the crystal marking on a CBAZ0 HUG2, CZAW0 W4D2 or CZAJL module |

**Decided by the ROM, not extracted here:** where ANY1's bank-fire cadence (every 3rd PIP) comes
from, if not PIPsC. A trace of the ch6/ch7 descriptor scheduling in ANY1 would give it. It
matters only for running ANY1 on a 4-cylinder engine, which C1A1 and M0M2 already cover.
