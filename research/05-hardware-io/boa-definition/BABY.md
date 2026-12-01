# 7af4e252 (BABY): a revision of GTAS4 (1GAA), ported by matching code

**Image:** `research/09-calibrations/7af4e252/roms/BABY.bin` (56 KB 8061, key
`v3-7af4e252a55a96f0`, checksum table 0x38B6). **Ledger:**
`research/09-calibrations/7af4e252/ledger.toml`. **Proof:** `emulator/tests/ledger_baby.rs`. The
port is from GTAS4's ledger and [GTAS4.md](./GTAS4.md), which carries the lineage to ANY1; every
address below is BABY's unless it says 1GAA's. Labels as in GTAS4.md. BABY's runs are 1GAA's
scripts with their addresses moved ([`tools/port_baby.py`](./tools/port_baby.py) `runs`; the
probes rebuilt from BABY's own bytes), in [`runs/baby/`](./runs/baby/) with their logs.

## 1. BABY against 1GAA

| Item | BABY | Label and evidence |
|---|---|---|
| walked code | 9515 instructions; **9340 align with 1GAA's, in order** (98 %), 5504 of them the same text | FACT (`align2.py` on `listing.py` listings) |
| linear code | 16497 of 17295 instructions align with 1GAA's | FACT |
| calibration | **15902 of 16384 bytes of 0xC000-0xDFFF are 1GAA's, in order** (difflib on the bytes); the rest are changed cells and inserted blocks | FACT |
| base registers | R72-R7C as 1GAA; Rf0 C000, Rf2 C2FC, Rf4 C4D6, Rf6 CC84, Rf8 CF00, Rfa D534, Rfc D7E6, Rfe D81A | FACT (`program`) |
| RAM | 1GAA's, except 0x015C-0x01FF, 4 bytes higher (Dsdrpm 0x0176, Iscflg 0x0177, the PFE word 0x01E6) | FACT (operand map) |
| census | 149 of the 156 rows of 1GAA's census find BABY's lookups at aligned call sites | FACT (`census_pair.py`) |

So BABY is the same strategy family one revision on: 1GAA's code with a few additions (§3), and
1GAA's calibration with some cells changed and blocks inserted for the additions. Whether Ford
called it GTAS4 or a later GTAS is UNKNOWN (no source names it).

## 2. The port

[`tools/xlate.py`](./tools/xlate.py) moves a 1GAA address to BABY's: code by the linear
alignment, calibration by the byte alignment, RAM by the operand map.
[`tools/port_map.py`](./tools/port_map.py) gives every GTAS4 entry's BABY address from the
operand map and the census pairing; the ones neither placed were read in the code at their
aligned instruction:

| Entry | BABY | How |
|---|---|---|
| spark tables | 0xD186, 0xD1D6, 0xD226, 0xD276 | census pairing (one call site), 80 bytes apart |
| MAF curve | **0xC03A** (`ad3w R42,Rf0,3a` at 0x20C8, 1GAA's 0x20A2 has 0x2A): a 16-byte block is inserted before it | listing |
| code table | 0x2398 (read at 0x270B) | listing |
| pump run-on | the immediate of `cmpw R14,400` at 0x8315: byte 0x8317 | listing |
| closed-loop timers | 0xC504 (`ad3w R30,Rf4,2e` at 0x726E) | listing |
| IDM table and heartbeat | 0xD8C8 (`[Rfe+0xAE]` at 0x45A1), heartbeat 0xD8D6, tolerance 0xD8DC | listing |
| speed limits | 0xD546 (`[Rfa+0x12]` at 0x6F71) | listing |

`port_baby.py ledger` then wrote each GTAS4 entry at BABY's address, its texts' 1GAA addresses
moved and its runs those of `runs/baby/`; `reverify` reads every reference from BABY's bytes
(69 checks pass) and the probes are attached again through the draft. **Every value the ledger
holds is the same as 1GAA's** (the references are equal), and every run gives 1GAA's result:

| Run (`runs/baby/`) | BABY | 1GAA |
|---|---|---|
| koeo_sti_only | 159 121 335 522 539 226 565 556 558 629 566 576, separator, 512 | the same |
| koeo_bench | 576, separator, 111; the prompt at 9.97 s | the same (9.96 s) |
| koeo_bench_kd | 111, separator, 111 | the same |
| koeo_bench_sw_closed | 577 at once | the same |
| koeo_idm_pulse_high | 226, 576 | the same |
| eng_hot_start | 720 rpm closed loop, lambda 1.000/0.998, Dsdrpm 45, no stored code | the same |
| koer_engine | the routine passes, 111 | the same |
| pw_1500 | HSO 6 and 7 once per revolution; 9547-9638 us against (2 x 1826 + 364) x 2.4 = 9638 | 1825 |
| ego_pairing | EGO1 at 896 counts: Lambse1 40960 to 32257, 0x035C 241 to 318 | 32244, 314 |
| rev_6100, rev_6250, rev_6400 | R2F 0x00, 0x05 (HSO 6 only), 0x09 (none) | the same |
| crank_thresholds | Re2 0xA4 to 380 rpm, 0x6C at 420 and 590, 0x69 at 620 and 500, 0x6C at 440 | the same |
| probes | 0xD1D6 +4: spark +2.0 deg; 0xC9F2 +8: Lambse1 +2048; 0xC9A2 +8: -2048; slopes halved: 0x035C 785 to 1045 and 1314; Load divisor halved: Load 14983 to 29973 | the same |
| pfe_word_writer | the PFE word 0x01E6 written at 0x37D6 | 0x01E2 at 0x3700 |
| axes | `axis` on 0xD1D6: the ledger's RPM and Load axes | the same |

The switches of GTAS4.md §2 are BABY's too (bytes at the moved addresses): ignition type
[0xD81C] = 4, PIPsC [0xD829] = 6, gearbox [0xD828] = 2, EGR type [0xD59A] = 1, brake
[0xCC87] = 1, the driver switch [0xD5B6] = 1, the pump-monitor tests [0xD87F] = 0. So BABY is an
automatic calibration with PFE EGR, the driver switch the self-test asks for (576/577) and the
EDIS IDM timed low, as 1GAA.

Changed calibration the ledger does not hold as a reference (FACT, bytes): the startup enrichment
0xC9A2 is a little leaner than 1GAA's 0xC908 (row 0 49, 51, 47 against 51, 55, 47; row 7 all zero
in both, so BABY has the after-start phase too); the four 10-column tables at 0xC124-0xC1F9
(1GAA 0xC114-0xC1E9, which its census reads) differ in one or two cells per row, and so does a
block at 0xD45C-0xD510 (1GAA 0xD356-0xD40A) whose readers were not traced.

## 3. What BABY adds (FACT code, role UNKNOWN)

- **A latched alternate idle mode.** 0x22EC-0x2396 (no 1GAA counterpart): while cranking, a
  word 0x01FA is filtered (through [0xD5D0], routine 0x62FB) toward 0x100 with STI open and 0 with
  it grounded (Rc6.3, 0x22F6). At or above [0xCCA2] = 192, or between [0xCCA4] = 64 and 192, the
  code clears Rdd.5 and the counters 0x015C-0x015E; at or below 64 (STI grounded), once the word
  0x015C has passed [0xCC92] = 1000, it sets Rdd.5 and writes the pair [0xCC8F] = 0x41,
  [0xCC8E] = 0xBE into KAM 0x077A-0x077B. Run baby/alt_idle: a hot start leaves 0x01FA at 256,
  the pair 0 and Rdd 0; cranking 6 s with STI grounded takes 0x01FA to 0 but 0x015C stays 0, so the
  pair is not written: what advances 0x015C is not traced. Running, 0x04C4-0x04C6 accumulates
  Ra8 x [0x0142] / 3600 and clears the pair once its high word passes [0xCC90] = 16. Rdd.6 is set
  while the pair is valid (0x077B = 0xFF - 0x077A, 0x2380-0x2393). Rdd.6 selects alternate values in
  the desired-idle sum (0x8ED3-0x8F01, 0x92A8-0x92C2, 0x9380-0x939D): Nubase [0xCC98]/[0xCC9C] = 90
  in place of [0xCD0A]/[0xCD0C] = 91, an adder [0xCC94] = 63 for [0xCC96] = 15 s in place of
  [0xCD0E] = 25 for [0xCD1F] = 2 s. INFERENCE: a service mode a technician enters by holding the
  self-test line while cranking, which changes the idle for a counted running time; what it is for
  is UNKNOWN. The ledger does not declare it.

Traced since (2026-12-01, [fragments/baby-additions.notes.md](./fragments/baby-additions.notes.md)):
the band is the other way about. Holding the line grounded takes 0x01FA to 0 and clears the timer
(what run baby/alt_idle saw); the mode is entered by working the line on and off with the key on,
so the filtered level stays between [0xCCA4] and [0xCCA2] (0.25 and 0.75) for 1000/1024 s; the
timer 0x015C is advanced by the timer list, to which BABY appends two entries (0xA6C4 for 0x015E,
seconds; 0xA6C7 for 0x015C, 1/1024 s), which is why `xrefs` finds no adder (run
baby-additions/alt_mode: STI worked at 5 Hz, Rdd 0x60 and the KAM pair 65/190 at 1.4 s). With
the mode on, Rdd.6 swaps in six curves (idle adder 0xC02A, drive-engagement lambda 0xC5C4,
underspeed fuel 0xC5E4, spark temperature normaliser 0xDA8C, closed-throttle spark 0xCF86, WOT
spark 0xCFCC, all on ECT) and eleven values; it lasts 65 key-ons and 16000 VSS pulses. What the
mode is for stays UNKNOWN; the ledger now declares it (entries named "latched mode").

## 4. Open items

GTAS4.md §15 holds for BABY, and: the role of the alternate idle mode and what advances 0x015C
(§3); the names of the changed tables at 0xC124-0xC1F9 and 0xD45C; and the strategy's name.

The gearbox (the A4LD on the 1991-94 Scorpio automatic, the kickdown switch, the codes and the
gearbox connector unplugged) is traced for both modules in [GEARBOX.md](./GEARBOX.md); BABY's
addresses are its section 6, its runs `runs/gearbox/baby/`.

## 5. The complete definition (2026-12-01)

GTAS4's complete definition ([COMPLETE.md](./COMPLETE.md)) was ported by matching code
([`tools/port_new.py`](./tools/port_new.py)): each new GTAS4 entry placed at the BABY address the
aligned BABY code reads (the lookup or calibration read at the aligned site), else by the byte
alignment of the two calibration areas, its reference re-read from BABY's bytes. Twelve placements
were corrected by hand where the site misleads ([`tools/port_fix.py`](./tools/port_fix.py)):
tables read from one shared call site (the gearbox schedules, the HEGO delay pair, the ISC
multiplier pair), the alternate idle constants read at the aligned instructions, and the WOT spark
vs ACT curve (BABY's inline call 0x8CEF carries 0xD124). The texts' addresses were moved by
xlate.py; where a text gives base-plus-offset arithmetic, the offsets are 1GAA's. Then BABY's own
reads were defined: the latched mode's curves and values and the open-loop lambda floor 0xD7F0
([fragments/baby-additions.notes.md](./fragments/baby-additions.notes.md)), BABY's 300-byte
timer list, and the code-area reads that the port placed wrong
([fragments/baby-p9-fix.notes.md](./fragments/baby-p9-fix.notes.md)). The wire faults, the stored
codes, the DCL link (p7-dcl-baby) and the self-test prompt are BABY's own, each run on BABY.
