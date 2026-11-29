# RUTH (ATAFF): sensors, I/O, outputs and monitors (RUTH full build R2, group C)

Research with runs, 2026-11-27, branch `claude/busy-gauss-4n3rk0` at 8fcb448 (worktree branch
`worktree-agent-af70dc42cbb00e93d`). Labels: **FACT** = code bytes at the address given, or a run;
**INFERENCE** = reasoned, with what would confirm it; **UNKNOWN** = hardware the code cannot show,
or a ROM path this pass did not read (said which). Addresses are `bank:addr`; image
`research/09-calibrations/ATAFF/roms/RUTH.bin`; calibration is bank 1.

Tools (kept in `tools/` and `probes/` of this folder):

- `tools/ruthdis.py`: `eec-dis` listings that step over the inline arguments (4 bytes after the
  function lookups, 2 after the fault-record helpers 8:7A23/7A88/7C08, 3 to 9 after the copy stubs
  0:8525..0:8A7B, 7 after 0:43CB) and print the absolute address of every `[Rxx+d]` operand.
  **The long-indexed form is unsigned, the short form signed**: `9b,ff,e0,00,00 cmpb R0,[Rfe+e0]`
  is 1:64D4, `b3,d4,ea,24 ldw R24,[Rd4+ea]` is 0x036A. The bytes decide; `eec-dis` prints both alike.
- `tools/ruth_timers.py`: the background timer list 1:8394 decoded (section 5.8).
- `tools/ruth_run.py`, `tools/ruth_injector_pw.py`: drive `eec-bench` (built from this tree,
  release) on the engine plant and read RAM. The run scripts are `probes/r2c-run1..6-*.txt`.
- The fault-code name of a record word is the table 1:79DA + (record - 0x0900) (rom-scout.md).

Runs (all on the engine plant, PATS route (c) as the profile lays it; nothing poked, no input held):

| Run | Script | What |
|---|---|---|
| 1 | `r2c-run1-warm-idle.txt` | 20 °C ambient, engine at 88 °C, start, 20 s idle |
| 2 | `r2c-run2-range.txt` | the R1 sequence: -7 °C start and warm-up at 10x, idle, dyno sweep, rev limit, a drive through four gears; lookups recorded |
| 3 | `r2c-run3-fault-records.txt` | warm start, 90 s idle, then 30 s held at 2500 rpm and 30 % throttle; the fault records 0x0900-0x0A7B read |
| 4 | `r2c-run4-dashboard.txt` | warm idle 100 s, then 20 s at 3000 rpm and 40 %; dashboard RAM against the plant |
| 5 | `r2c-run5-pulse-width.txt` | 3000 rpm and 40 %: injector HSO commands against the pulse-width word |
| 6 | `r2c-run6-fans.txt` | warm idle, then the engine set to 108 °C: the fan flags |

## Summary

1. **The temperature bytes are 2 °F per count (FACT, runs 1, 2, 4).** Rc5 (ECT) reads 96 at a plant
   coolant of 89.6 °C (192 °F) and 100 at 93.5 °C; Rc6 (ACT) reads 56 at 45.3 °C and 52 at 40.4 °C;
   the start-up ECT byte 0x02DF reads 9 after a -7 °C start. This settles the README's CONFLICT
   on the thermistor curve's unit for the two bytes every lookup uses. Entries of other groups
   that give Rc5 or Rc6 breakpoints in °C (for example the axes `b3_ect6a`, `b3_ect6b`,
   `b3_ect7`) are in the wrong unit: -10/0/120 counts are -20, 0 and 240 °F.
2. **The A/D map is traced for every scanned channel but two** (section 2). New: channel 5 is the
   A/C pressure input (transducer path off, **switch path on**), channel 6 the power-steering
   pressure switch, channel 7 the EGR pressure feedback, channel 12 the HO2S heater current,
   channels 13 and 14 the intake-runner monitors, channel 15 the purge-valve monitor, channel 2
   the range or clutch input (unused on RUTH), expander channels 0x0F and 0x11 the fuel level.
   Vehicle speed is a period capture at 0x0C2C-0x0C2F, converted by the code's own constant from a
   900 kHz count.
   **Corrected by R5** (`r5-engine-vehicle.md` section 5): 0x0C2C is the automatic's output-shaft
   input (4 pulses a revolution, 1:4F97); RUTH's vehicle speed is the device at 0x0C18 with its
   divider at 0x0C14.
3. **Two held inputs bend today's runs (FACT, runs 3 and 6).** The plant's default of 512 counts on
   A/D channels 5 and 6 reads as "A/C pressure high" (R64 bit 4) and "power-steering load" (R57 bit
   4): both cooling fans are commanded on at every temperature and the idle and A/C logic see a
   steering load. R4 must give those pins their rest levels (section 7).
4. **The output drivers are five serial driver bytes R9B-R9F, written to the 0x0C80 device under
   the select codes FE FD FB F7 7F**, with a read-back byte each (Ra0-Ra4) that the circuit tests
   read (section 3). Their bits: MIL, low fan, secondary air, intake runner control, two shift
   solenoids, A/C clutch cut, high fan, a software-pulsed EVAP solenoid, four HO2S heaters. Idle
   air and the EGR regulator are the two duty channels under select DF. The fuel pump is a
   pulse-width output of the same device (0x0C48/0x0C4C), canister purge is DCO2.
5. **The OBD monitors are gated by one mask, 1:6816 = 0x12 (FACT).** Only bit 1 (the component
   tests) and bit 4 (the fuel-system monitor) are set. Catalyst (bit 0), EVAP (bit 2), bit 3, HO2S
   (bit 5), EGR (bit 6) and misfire (bit 7) are off, which is why R1 never reached the misfire
   normalisation tables, the heater-current transfer or the catalyst verdict. The misfire path also
   needs a chip behind the expander that the emulator does not answer (P1309 pending in run 3).
6. **Dashboard RAM is confirmed by run** for RPM, ECT, ACT, spark, supply volts, MAF and injector
   pulse width; the lambda words and the open-loop flag are named from earlier notes and read
   plausibly; vehicle speed is not driven by the plant yet (section 6).
7. Of the 66 entries: **22 FACT, 40 INFERENCE, 4 still open** (section 5.9). Each open one names
   the word whose writer was not read.

## 1. Conventions that later sections use

- RAM bases (8:23E6-8:241A) and calibration bases (8:F062) as ATAFF-v4r. An odd word register
  addresses RAM bank 1: word `R77` is 0x0176, word `Rb9` is 0x01B8, word `Rc3` is 0x01C2. A byte
  operation on the same register number is the plain byte (byte R9D is 0x9D, not 0x019C).
- `cmpx a,b; jc` jumps when a >= b (unsigned), `jnc` when a < b, `jgtu` when a > b, `jleu` when a <= b.
- A fault record is a word at 0x0900-0x0A7B. 8:7C08 clears it, 8:7A23 and the stub 0:8525 set it.
  At rest a record reads 0x2800 (run 3); a pending fault reads 0x28C1, a stored one 0x80A0.

## 2. The A/D and expander channel map

Task 4 (8:25D1) scans the list 1:7B82 (ATAFF-v4r section 2). Each row below adds the consumer.
A/D words are the 10-bit result in bits 15-6. "Rest" is what a real, healthy pin holds.

| Pin | RAM word | Role | Label | Evidence | Live on RUTH? |
|---|---|---|---|---|---|
| ad:0 | 0x0364 | transmission fluid temperature | FACT path, INFERENCE name | 8:C74B through 1:20C6; P0712/P0713 at 8:C73E-8:C7C7; filtered 0x12B0 | read; automatic only uses it |
| ad:1 | 0x0366 | fuel tank pressure | FACT path, INFERENCE name | fn 1:2D5C at 8:7F24 into 0x1404; P0452/P0453 at 8:7F65-8:7FCB | EVAP monitor off (1:6816 bit 2) |
| ad:2 | 0x0368 | transmission range sensor, or the clutch input on a manual | FACT path | range windows 1:67C0-1:67C6 and P1705 at 8:4958-8:4982 (called only for 1:36F4 >= 3, 0:690A); clutch compare with 1:5216 = 0x8000 at 9:65CF (P0704) and 9:6657 | **no**: P0704 is off (1:373F = 00) and the drive flag takes the 1:36F4 <= 2 branch (9:660B), which does not read the pin |
| ad:3 | 0x0380-0x0386 | throttle position | INFERENCE (v4r) | 8:456C-8:4585 | yes |
| ad:4 | 0x01B8 | a switch on an analogue pin | UNKNOWN role | 8:414E: at or below 1:51F2 sets R59 bit 3, only when 1:51F4 is non-zero | **no**: 1:51F4 = 00 |
| ad:5 | 0x036A | A/C pressure: transducer (fn 1:385E) and high-pressure switch | FACT path, INFERENCE name | transducer 8:345A-8:35C3 with P1461/P1462/P1463; switch 0:AC54-0:AC68: at or below 0x8000 sets R64 bit 4 | transducer **off** (1:373D = 00); switch **on** (1:373A = 01) |
| ad:6 | 0x02DC | power-steering pressure: sensor (fn 1:3B90) or switch | FACT path | 8:42A4: 1:36F1 non-zero takes the sensor (P0552/P0553/P1550), else 1:36F0 non-zero takes the switch 8:445F (above 1:6488 = 0x0200 sets R57 bit 4 when 1:6486 = 01; P1650/P1651) | **switch** (1:36F1 = 00, 1:36F0 = 01) |
| ad:7 | 0x036C | EGR pressure feedback (DPFE) | FACT path, INFERENCE name | 9:68F1-9:6983: filtered into 0x133A, with rest values learned into KAM 0x08A0/0x08A2; 0x133A is read by the EGR loop 0:75C6-0:7662 | read; EGR monitor off (1:6816 bit 6) |
| ad:8 | 0x036E | ECT | FACT | v4r; P0117/P0118 | yes |
| ad:9 | 0x0370 | ACT | FACT | v4r; P0112/P0113 | yes |
| ad:11 | 0x01C2 | a switch on an analogue pin | UNKNOWN role | 8:344C: above 0x8000 sets R56 bit 5; readers 8:BAA1-8:BAAD (R56 bit 4, with 1:2624) and the status builder 0:4B4F | read |
| ad:12 | 0x0374 | HO2S heater current | INFERENCE (strong) | fn 1:3896 at 9:919D inside the heater monitor (section 4.5) | **no**: monitor mask bit 5 clear |
| ad:13 | 0x1130 | intake-runner monitor 1 | FACT path | 8:EF60 through 8:EFEF (windows 1:2376-1:237A) with P1516/P1517/P1518 | yes: P1518 pending in run 3 |
| ad:14 | 0x1132 | intake-runner monitor 2 | FACT path | 8:EF80 | **no**: 1:236D = 00 |
| ad:15 | 0x0372 | purge-valve monitor | FACT path | 9:8428-9:848C: against 0x141C (duty on) or 0x141E (duty 0), filter 0x1414 above 1:6624 sets P0443 | yes: P0443 pending in run 3 |
| ext:1 | 0x0376 | MAF | FACT | v4r | yes |
| ext:2, ext:3 | 0x01A0, 0x01A8 | upstream HO2S | INFERENCE (v4r) | | yes |
| ext:4, ext:5 | 0x01A4, 0x01AC | downstream HO2S | INFERENCE (v4r) | | no (1:273A = 00) |
| ext:6 | (direct) | knock sensor | INFERENCE (v4r) | 8:E315-8:E35C with P0325/P0326; knock stepping off (1:3F04 = 00) | the P0325 routine only |
| ext:8 | 0x0378 | supply volts | INFERENCE | 8:3F4F-8:3F7C into 0x1238 (run 4: 58240 = 14.22 V x 4096 at 14.2 V) | yes |
| ext:9 | 0x037A | pressure-control solenoid monitor | INFERENCE | 8:ADB8 into 0x127C, compared at 8:ACEF beside P1746/P1747 | automatic only |
| ext:10 | 0x037C | a second transmission solenoid monitor | INFERENCE | 8:A490 into 0x13D0 (v4r wrote 0x1350), compared at 0:A743 beside P1788/P1789 | automatic only |
| ext:15, ext:17 | 0x143E, 0x1440 | fuel level and its reference | FACT path, INFERENCE names | 8:7FE0-8:813F: 0x143E against 0x1440 x 0x70 and the supply byte, filtered into 0x1442; P0460 at 8:80FB | read |

Not scanned: internal channel 10.

**Vehicle speed (FACT path, INFERENCE name; the name is wrong, corrected by R5: this is the
output-shaft input of the automatic's code, `r5-engine-vehicle.md` section 5).** Every second tick reads the device at 0x0C2C (a
stamp that changes with each new edge, with byte 0x0C2D) and the period at 0x0C2E/0x0C2F
(0:239B-0:23CB). The period is multiplied by [Ree+4C] = 1:85CA = 0x3555 / 65536 = 1 / 4.8 and
filtered into word 0x1200, clipped at 0xFA00 (0:23CD-0:2407). The speed routine divides the
constant [Ree+2C] = 1:85AA = 187,500, the master timer's ticks per second, by 0x1200 (0:2D9B-0:2DA3;
also 8:92B4). So 0x1200 is the pulse period in timer ticks and the device counts at 4.8 x 187.5 kHz
= **900 kHz** (INFERENCE from the two constants; FTE1's device is read as 900.9 kHz). P0500 is set
by 8:4085-8:4116 when the "should be moving" flag R67 bit 6 (section 4.6) holds with the speed byte
0x118F below 1:67C8. In run 2, at 32.7 mph in third gear, 0x1200 stays 0xFA00 and 0x1018/0x1019
stay 0: **the plant does not drive this input** (FACT). The pulses per mile were not read
(8:92B4 with 1:4F97 = 4).

**Digital inputs (FACT paths, INFERENCE names).**

| Source | Debounced into | Bit | Role | Evidence |
|---|---|---|---|---|
| port 0x0F30 (read at 0:234C) | Rc0 | 0 | fuel pump monitor | 0:6DA5, 0:6DD9: P0231 when the pump is commanded and the bit is clear; P0232 the other way |
| | | 1 | transmission control switch | 8:B9B7-8:BA22, P1780 |
| | | 3 | octane plug | 8:39D9 (with 1:3F1C), 8:8D79 beside P1390 |
| expander LSSI B, read in the tick's loopback (0:233F) | Rc1 | 3 | brake switch | 8:3730 (when 1:36EA = 01) into R6A bit 5; P0703/P1703 |
| | | 4 | A/C demand | 8:CB4C into Rad bit 3; P1464 |
| device 0x0C84, XOR 0x20 (0:236E-0:2390) | R96 | 5 | read by the cam-timing block 8:E8A9 | role UNKNOWN |
| | | 2 | read at 0:84DA | role UNKNOWN |

## 3. Outputs

### 3.1 The driver bytes on the 0x0C80 device

Every fourth tick (0:2414-0:2485) sends one of five bytes: select 0x0C8B = 1:7CBD + i
(**FE FD FB F7 7F**), data word 0x0C82 = byte [0x9B + i] masked by 1:7CB8 + i (CC CD DF FC FF),
then reads 0x0C82 back into [0xA0 + i]. The tick also refreshes R9E alone under select F7 while
R63 bit 3 is set (0:2217-0:222F). Loop B (0:26FE-0:276B) sends the two duty bytes R99 and R9A under
select **DF** with 1 or 2 in the odd byte. In the terms of `[machine] device_select`
(`"0x0C82 select 0x0C8B codes 0xFE 0xFD 0xFB 0xF7 0x7F odd 0xDF"`) the channels are 0-4 for
R9B-R9F and 6 and 7 for R99 and R9A.

| Byte.bit | Channel pin | Drives | Label | Evidence | Fitted on RUTH? |
|---|---|---|---|---|---|
| R9B.2 | dev 0.2 | low-speed fan | FACT path, INFERENCE name | 8:CF2B-8:CF44 from Rae bit 4; read-back Ra0 bit 2 with P1474 at 8:CEE1-8:CF04 | 1:3824 = 01, polarity 1:3827 = 00 (set = on) |
| R9B.3 | dev 0.3 | malfunction lamp | INFERENCE | 8:7742-8:77CF: on from the stored-code state (0x0872, 0x09EE, 1:6814/1:6815), toggled every 4 counts of the 1/8 s timer 0x172A while R67 bit 7 (a flash); held on by the RAM-test failure loop 8:7CB7 | clear in every run |
| R9C (whole byte) | dev 1 | written by the secondary-air task | FACT | 8:2977, 8:2A0B | |
| R9C.0 | dev 1.0 | secondary air pump | FACT path, INFERENCE name | task 66 (section 5.2); read-back Ra1 bit 0 with P0412 | **no**: 1:3851 = 00 |
| R9C.3 | dev 1.3 | intake runner control | FACT path, INFERENCE name | 8:F013-8:F02C from 0x1140 bit 1; with 1:2358 = 00 the output bit is the command bit (bit set = output set; this row said the opposite until R9, `r9-inputs.md` section 1); read-back Ra1 bit 3 with P1520 at 8:EF10 | yes: set at idle (R9C = 0x08, runs 1-6) |
| R9D.0, R9D.1 | dev 2.0, 2.1 | shift solenoids 1 and 2 | INFERENCE | 8:A102-8:A11E; read-back Ra2 bits 0, 1 with P0750/P0755 | automatic only; 0 in runs |
| R9D.4 | dev 2.4 | a transmission output | UNKNOWN role | 8:C2FA-8:C302 from 0x114C bit 5 | 0 in runs |
| R9E.2 | dev 3.2 | A/C clutch cut-out | FACT path, INFERENCE name | 8:CCE0-8:CCF9 from R6A bit 6 with 1:3823 = 01 and polarity 1:3822 = 01: the bit is **set while the clutch is not commanded**; read-back Ra3 bit 2 with P1460 at 8:CD69 | set in every run (A/C never asked) |
| R9E.3 | dev 3.3 | high-speed fan | FACT path, INFERENCE name | 8:CF47-8:CF58 from Rae bit 7; read-back Ra3 bit 3 with P1479 | 1:3825 = 01 |
| R9E.4 | dev 3.4 | an EVAP solenoid, pulsed in software | FACT path, INFERENCE name (canister vent) | 9:8BB2: duty word 0x1400, period 1:661E, on-time 0x12F4 and period 0x12F6 timed by the tick (0:21E0-0:2214, R63 bit 3); duty 0 clears the bit, 0x8000 sets it; read-back Ra3 bit 4 in the P1451 routine (8:81C4) and the purge routine (9:8278) | duty 0 in runs |
| R9E.0, R9E.1 | (masked out) | not outputs: the read-back bits Ra3.0 and Ra3.1 are inputs; Ra3 bit 1 is the fuel-pump primary monitor (P0230, 0:6D0C) | FACT | mask 1:7CBB = FC | |
| R9F.0-3 | dev 4.0-4.3 | the four HO2S heaters | INFERENCE (strong) | 0:6864-0:6876 from byte 0x157A; the fitted bytes 1:676E-1:6771 = 00 00 01 01 and the read-back Ra4 are combined at 0:6892-0:68BB; the heater monitor shares 0x157A-0x157D | R9F = 0x03 at idle (two heaters on), 0 while driving in run 2 |
| R99 | dev 6 (odd 1) | EGR vacuum regulator duty | FACT path, INFERENCE name | R99 = word R69 x 255 x 2 >> 16 (0:7515-0:7520); R69 is the output of the EGR loop that reads the pressure feedback 0x133A (0:7482-0:74CF) | 0 at idle, 229 at 3000 rpm and 40 % (run 4, 0x0168 = 0x7333) |
| R9A | dev 7 (odd 2) | idle air | FACT | ATAFF-v5r section 2.4 | 53 to 126 in runs |

With no `device_select` in `[machine]`, the session keys a channel by the odd byte alone, which is
how today's `signal.isc = dev:0x0C82.2` works. Declaring the select codes moves idle air to channel
7; the two must change together (proposed entries).

Byte R95 goes to 0x0C8D on every pass of the device set-up (0:2656, 0:26E6) and has no byte
writer in the listings, so it stays 0 (FACT for the listings; INFERENCE that nothing else writes it).

### 3.2 Pulse-width outputs of the 0x0C00 device

The tick's third sub-task copies four words to the device (0:26C3-0:26E4): 0x14BA to 0x0C40,
0x14BC to 0x0C44, 0x14BE to 0x0C48, 0x14C0 to 0x0C4C, each with a zero byte at the odd address.

| Registers | Source | Drives | Label | Live? |
|---|---|---|---|---|
| 0x0C48 period, 0x0C4C high time | 0:6C6C-0:6CB6: duty word 0x02E8 (0x8000 = full, inverted when 1:6712 is non-zero), period from 1:6710 = 120 | **fuel pump** | FACT path, INFERENCE name: 0x02E8 is the word the P0231/P0232 routine compares with the on value 1:670C = 0x8000 and the off value 1:670E = 0 (0:6D8F-0:6DF5) | yes: 0x02E8 = 0x8000 in run 4 |
| 0x0C40 period, 0x0C44 high time | 0:4352-0:43CA, called from every tick (0:2327): duty 0x1468 from the three-term loop 0:4270-0:434D | the cam-timing actuator (INFERENCE: its words are used by the block that sets P1380/P1381/P1383, 8:E5DF-8:E98B) | INFERENCE | not traced whether the loop runs; 1:4D32 = 00 switches off the related tasks 59, 71 and 73 |

No pin kind reads a device word pair as a duty yet. R4 needs one for the fuel pump, or a `reg:` pin
on the high-time word.

### 3.3 The A/C logic (tasks 15 to 19)

FACT paths; the A/C names follow P1460 and P1464.

- Task 15 (8:CB48): Rad bit 3 = the demand input Rc1 bit 4.
- Task 16 (8:CB7B): Rad bit 7 = A/C allowed. Inhibits: R64 bit 0 (pressure transducer high, never
  set on RUTH), R6B bit 6 (ECT above 1:3806 = 124, 248 °F; cleared below 1:3805 = 119), Rad bit 4
  (RPM below 1:380A = 400 rpm, cleared above 1:380C = 600), Rad bit 5 (RPM above 1:3810), Rad bit 2
  (TP above 1:3814 for longer than 1:3818), R70 bit 0, R73 bit 7, and Rc8 (seconds since the
  crank ended) below 1:3808 = 2. Once clear of them, A/C is allowed after the off-timer 0x171A
  (1/1024 s) reaches fn 1:63A8(RPM) / 2: 2 s above 710 rpm, 5 s below 680 rpm.
- Task 18 (8:CC7C): R64 bit 6 (A/C load) and R6A bit 6 (clutch command) follow Rad bit 7 through
  the on-timer 0x171C (clutch after 1:3816 = 3072 counts, 3 s) and the release delays fn 1:7800 and
  fn 1:7818, both flat 0.
- Task 17 (8:CD28) runs the two timers; task 19 (8:CD62) is the P1460 circuit test.

### 3.4 The fans (task 65, 8:CDA2)

Rae bit 3 is the low-fan request, bit 6 the high-fan request, bits 4 and 7 the commands after
their delays (0x16E2 against 1:382C; 1:3836). ECT above 1:383F = 106 (212 °F) asks for the low fan
and at or above 1:3838 = 109 (218 °F) for the high fan (8:CDA9-8:CE55). **R64 bit 4 forces both**
(8:CDFC, 8:CE20), and R64 bit 4 is the A/C pressure switch on A/D channel 5 (0:AC54-0:AC68, on
because 1:373A = 01). Run 6: at 88 °C Rae = 0xD8, R9B = 0x04, R9E = 0x0C: both fans commanded on,
because the plant's default 512 counts read 0x8000, which is not above 0x8000. A real, open switch
holds the pin high. This is a plant default, not a module fault.

### 3.5 DUCE, HLOS and HSO

- **DCO2 = canister purge** (FACT path, INFERENCE name): 9:8BA5 sends duty word 0x1112 through
  8:E0BD, called from the purge block 9:8211-9:8222 when 1:3794 is non-zero (01). 0x1112 is the
  duty the purge-valve monitor checks (9:842E). In every run 0x1112 = 0: purge never opens, which is
  the fuel group's enable chain, not an output fault.
- **DCO3** (duty 0x1274, 8:CAE2): its block 8:CA80 takes the DCO branch only for 1:36F3 above 3
  (8:CA85); 1:36F3 = 00, so it is not driven. Transmission output, role not traced.
- DCO0, DCO1 and DCO7 have periods and no width writer (v4r); nothing new.
- HLOS values as v4r section 4.
- HSO: the only commands in the listings are the injectors 0-5, the SAW on 8, channel 9 (off,
  1:3F04 = 00), the tick's burst on channel 6 and the timer 0x16. The burst (0:2270-0:22B1) sends
  HSO6 high then low after [Ree+4] / 8 ticks, once per 10 counts of the byte 0x171E up to 50, while
  0x03CB bit 0 is set. What sets 0x03CB bit 0, and what HSO6 drives, were not read (still open).
  9:305E writes a command taken from a table indexed by 0x0212; not read.

## 4. The OBD monitors

### 4.1 The mask and the scheduler (FACT)

The monitor scheduler (8:7541-8:76F2; its caller was not read) loads R26 = **1:6816 = 0x12** at 8:7564 and builds the run flags in R89:

- bits 1, 4, 6 and 7 are copied through the mask 0xD2, less the blocked bits R7B, and only where
  the entry conditions R79 (bits 4 and 7 always) allow (8:7564-8:7581);
- bits 5, 3, 2 and 0 are granted one at a time by the state byte 0x13B0 (states 1-3, 5, 6 and 7-8)
  when R26 has the bit and R79 has the entry condition (8:7592-8:76EE).

| Bit | Monitor | Named from | 1:6816 | State in runs |
|---|---|---|---|---|
| 0 | catalyst (P0420/P0430) | 0:93D2, 0:9479, 0:94DF; entry R79 bit 0 at 0:946E | 0 | never runs |
| 1 | component tests | every circuit test asks `B1,R89` (fans 8:CED8, A/C 8:CD7D, steering 8:42ED, air 8:2B3A) | **1** | set (R89 = 0x12) |
| 2 | EVAP (P0442, P0455, P1450) | 8:8189, 8:8499, 8:84BF, 8:8BAB, 9:8247, 9:83E3; entry at 8:847D, 8:8B75 | 0 | never runs |
| 3 | not identified; purge is held while it runs (9:8718) and it blocks the catalyst monitor (0:9496) | | 0 | never runs |
| 4 | fuel system (P0171-P0175) | 0:9EF4, 0:9F61 with records 0x09E6 and 0x09EA | **1** | set |
| 5 | HO2S (response and heater) | 8:D0BB, 8:D18B, 8:DCB8, 9:8EB0; entry at 8:D341 | 0 | never runs |
| 6 | EGR (P0400) | 0:7586; entry R79 bit 6 at 0:7583 | 0 | only in a test mode (R76 bit 0, R77 bit 1) |
| 7 | misfire (P0300-P0306) | 9:34AE, 9:3727, 9:3F53; entry R79 bit 7 at 9:3724 | 0 | only in a test mode (R76 bit 1) |

Run 3 and run 6 read R89 = 0x12 and 0x13B0 = 0x0D. That the bit names are the monitors is
INFERENCE from the routines that test each bit; the mask value and the gating are FACT. 1:6817 =
0xFF sits beside it; the listings show no reader of it.

The mask agrees with 1:273A = 00 (no downstream sensors): this 1996 European calibration runs the
component tests and the fuel-trim monitor only.

### 4.2 Misfire (task 97, 8:F182 -> 9:3163)

- 1:64B4 = 01 selects the path 9:5658 / 9:4552, which exchanges settings and results with a
  device behind the expander (commands 0xED/0x6D, 0xFA/0x7A and 0xA9/0x29 of ATAFF-v4r section 2);
  1:64B4 = 00 would take the software path 9:3FA6 / 9:3194. The device's fault is **P1309** (9:597A).
  INFERENCE: the misfire detection chip (P1309 is its code). Run 3: **P1309 pending** (0x28C1),
  because the emulator's expander does not echo LSSI D (ATAFF-v4r "Hx-D").
- Common part 9:3453: the RPM-change threshold 0x05DA, the gates of 0x0E0F and the region tables
  1:6A3A (cell below 1:64D5 sets 0x0E0F bit 4) and 1:6A8A (cell at or below 1:64D6 sets 0x0E0E bits
  7 and 6); entry conditions into R79 bit 7 (9:36B8-9:3724): time since start, ECT between 1:64E7
  and 1:64E6, the speed and load windows.
- Evaluation 9:377A, reached only while R79 bit 7 is set and the monitor may run (R89 bit 7, or
  R76 bit 1): the normalisation tables 1:6ADA and **1:6B2A** (into 0x0DBE) and the threshold table
  **1:69EA** (into 0x0DCE, 9:39C9). With mask bit 7 clear this is the part R1 never reached.
- Chip settings by RPM and load: 1:6B7A (9:5801, when 1:655B = 00), 1:6BCA (9:58F3, when
  1:655C = 00) and 1:6C1A (9:59FD); all reached in run 2.

### 4.3 Catalyst

0:93CE-0:9476 builds the entry flag R79 bit 0: time since start above 1:26B0, the crank timer
0x173A past a limit picked by the start ECT (1:26B6/1:26B7 choose 1:26A8, 1:26A6 or 1:26AC), ECT
between 1:271F = 87 (174 °F) and 1:271E = 115 (230 °F), ACT between 1:271C = 10 (20 °F) and 1:271B =
90 (180 °F), the word 0x1178 between 1:26A2 and 1:26A0, load below 1:2714 and TP below 1:2716. The
test runs when R89 bit 0 is granted (8:7686-8:769C needs R26 bit 0); the verdict 0:94DB sets P0420
and P0430 from 0x068A/0x068B bits 5 and 6. **Off on RUTH** (mask bit 0 = 0; FACT).

### 4.4 EGR

Mask bit 6 = 0, so 0:7586 lets the flow test run only in a test mode. The EGR control itself
(task 50, trace-2 section 2) is not gated by the mask. The pressure feedback is A/D channel 7
and the regulator is device channel R99 (sections 2, 3.1). The plant gives the feedback no value
(0x036C = 0x8000 in run 3), so the learned rest values 0x08A0/0x08A2 are the default 512 counts.

### 4.5 HO2S and heaters

The heater monitor is the state machine at 9:9114-9:9277 (byte R24, states 0x64-0x68): it needs
0x157D bit 5, the 1 s timers 0x17B4 above 1:678A = 60 and 0x17B5 above 1:6790 = 30, and the words
0x1154 and 0x08CC inside 1:677A-1:6780; it then reads A/D channel 12 through fn 1:3896, scales by
1:678C = 208 over the supply byte, stores one current per heater (0x03DA, 0x03D8, 0x03D6, 0x03D4)
and compares with 1:6782-1:6788 for the heaters fitted (1:676E-1:6771 = 00 00 01 01). 1:678B = 01
switches the test on, but its caller chain needs R89 bit 5 (9:8EB0), which the mask denies.
The switching tests P1131/P1132/P1151/P1152 belong to R3's chain.

### 4.6 Component tests that the runs trip (FACT, run 3)

Fault records after 90 s of warm idle, then 30 s held at 2500 rpm and 30 %:

| Code | Record | State | Cause |
|---|---|---|---|
| P0231 | 0x0A06 | stored (0x80A0) | fuel pump commanded (0x02E8 = 0x8000) and the monitor bit Rc0.0 (port 0x0F30 bit 0) reads 0 |
| P1309 | 0x09E4 | pending (0x28C1) | the misfire chip behind the expander does not answer |
| P1518 | 0x0946 | pending | intake-runner monitor A/D 13 reads 0 against the command |
| P0443 | 0x0974 | pending | purge-valve monitor A/D 15 reads 0 with the duty at 0 |
| P0500 | 0x095E | pending, after the hold | "should be moving" with no speed pulses |

A/D channels 13 to 15 read 0 in the module (0x1130, 0x1132, 0x0372 = 0) while the bench reports
512 for them: the converter model does not serve those three channels (FACT, run 3).

`fn 1:68D4` (entry `t83_ect`) is the load threshold of the "should be moving" flag, R67 bit 6
(8:BAE2-8:BB24): set at 1800 to 4000 rpm with load at or above the function of ECT and Rb0 bit 0,
or at 2000 rpm and more with load at or below 1:68D2 (overrun).

`fn 1:7858` (entry `t5_fn_7858`) is the P0125 time limit against the inferred ambient word 0x0A7E
(8:39A6-8:39CA). It is consulted only with ECT at or below 1:3E40 = -20 counts (-40 °F).

### 4.7 MAF scale

The MAF flow word 0x1312 reads 113 at 11.4 kg/h and 1114 at 111.5 kg/h (run 4), 0.1 kg/h per
count. This is **not independent evidence**: the plant makes the sensor signal from the same curve
1:22A8 with the ledger's 0.1 kg/h. The unit stays INFERENCE. Lead for the fuel group and R5: the
load is air charge 0x0198 x 32768 / 1:3004 (8:2EBA-8:2EC9), and 1:3004 = 4803. Read as pounds x 2^22
it is 0.5194 g, the air in 0.424 l at 1.225 g/l, six of which are 2.544 l. That reading is
numerology until the charge word's unit is traced; it is recorded because it matches one of the
published displacements exactly.

## 5. The entries

### 5.1 Task 44, the hot-restart multiplier (9:673F; entries f_31c6, f_31de, f_31f6, f_320e, f_3226, f_323e, t_325e, t_3277, t_3290, ax_323e, ax_3226)

FACT (code):

- KAM bytes 0x0898 and 0x0899 keep ACT and ECT. They follow the live values while the product is
  at or below 1:31C0 = 123 (9:686A-9:6875) and after a KAM loss (9:6740).
- KAM word 0x08EC is an engine-off time accumulator: the boot reads a time from the expander
  (command 0x65, 8:2312-8:2338) into 0x12F0 and adds it once (8:233C -> 8:4544), capped at 3360;
  it is zeroed once 0x17DE passes 1:31BF = 15 s (9:6756-9:6761). 0x08EA is its copy at the first pass.
- T1 = cell of 1:325E, once per power-up (Rac bit 6): column = fn 1:31C6 of the rise of ACT and ECT
  over the kept bytes (weights 1:31C3, 1:31C2), row = fn 1:31DE of ACT x 1:31C4 / 128 + ECT.
- T2 = cell of 1:3290: column = fn 1:3226 of the seconds since start, row = fn 1:320E of the
  air-flow word 0x0170.
- T3 = cell of 1:3277: row = fn 1:31F6 of kept ACT x 1:31C5 / 128 + kept ECT, column = fn 1:323E
  of 0x08EA.
- 0x1220 = T1 x T2 x T3 >> 6; 0x06B8 = 0x06BA = 0x1000 + 0x1220 (9:7DD3), which the
  injector-constant task 9:6B05 combines with the slope words 1:32AA and 1:32AC of the two banks
  (9:6B09-9:6B48) before it writes 0x032E-0x0338.

INFERENCE: a hot-restart correction of the injector flow (hot fuel after a soak), from its inputs
and from where the product goes. It would be confirmed by a run with a hot soak, which needs the
expander's engine-off timer answered (R4). Run 2 reads 0x1220 = 0 and 0x06B8 = 0x1000.

0x0170 is an air **flow** (air charge x cylinders x RPM, 8:2EA0-8:2EB7), not air per event as the
census named it: 636 at 11.4 kg/h, 5998 at 111 kg/h (run 4).

### 5.2 Task 66, secondary air (8:2976; f_3dfe, f_3e0a)

FACT: the task owns output byte R9C and the P0412 record. With the system fitted (1:3851 non-zero)
and the engine not too warm (ECT above 1:3854 and ACT above 1:3852 disable it), the pump bit R9C.0
is set while fn 1:3DFE < Rc8 < fn 1:3E0A, X = the start-up ECT byte 0x02DF and Rc8 = seconds since
the crank ended (8:2AD7-8:2B18). **1:3851 = 00**: RUTH takes 8:2A44 and never reads the two
functions.

### 5.3 A/C (t16_rpm, t18_rpm_a, t18_rpm_b), A/C pressure (ad5_transfer), steering pressure (f_3b90, ax_3b5c)

Sections 3.3, 2 and 3.4. `t16_rpm` is not reached because the plant never raises the A/C demand;
`ad5_transfer` and `f_3b90` are off by calibration (1:373D = 00, 1:36F1 = 00).

### 5.4 Task 39, throttle release in gear (9:7206; the ten t39 entries)

FACT:

- X of the eight "set" functions is byte 0x100F = (R77 / 2) / byte 0x1019, clipped at 0xFF
  (8:3D1E-8:3D30): engine speed over road speed. 9:6739 presets it to 0xFF.
- 1:34BC = 00 clears Rc3 bit 3, so RUTH reads set 2 (1:78E8, 1:7910, 1:7938, 1:794C) into 0x06C4,
  0x06C6, 0x06D2 and 0x06D3; 1:34BB = 01 takes the path 9:747E / 9:7546 / 9:75DD.
- 9:747E keeps the TP at the start of a release (0x06C8) and its rate (0x03C8); 9:7546 compares
  them with 0x06C4 and 0x06C6, the timer 0x1784 with 0x06D2 and the speed kept at the release
  (0x06D1) with 0x06D3, and sets bits 7, 6 and 3 of 0x03AC and Rc3 bit 1.
- 9:2321-9:23C6 turns those flags into the word 0x0762 (0x7F80 at rest; run 2), using 0x079E,
  0x07A8 and the byte 0x06D0 chosen by 9:75DD from fn 1:7988 and fn 1:79B0 of the engine speed
  captured when the drive flag R73 bit 4 drops.

INFERENCE: 0x0762 is a torque request used to damp the driveline on a throttle release and during
a gear change; the five breakpoints 190, 120, 80, 57 and 42 are the gears, and with the MTX-75's
ratios they put byte 0x1019 at 0.5 mph per count (190 rpm per mph in first gear). Confirmation needs
the speed input driven: in run 2 X sits at 255 in every gear.

### 5.5 Task 12, the VID fuel letter (8:39D2; t12_fn_77f0)

FACT: with 1:6481 = 01 the task reads the VID block at 9:FF00 (pointer 1:36FA, bank 1:36FC):
byte +0x95 must not be 0xFF, the words +0x80 to +0xFF must sum to 0 (else P0605), byte +0x96 = 'A'
(or the octane plug, when 1:3F1C is non-zero) sets bit 5 of 0x03AC, byte +0x98 = 'A' sets 0x034F, and byte +0x97 goes
through fn 1:77F0. A result equal to 1:6483 = 91 is stored in 0x06DE and sets bit 4 of 0x03AC, which
adds the spark table 1:4524 (8:60B8); otherwise 0x06DE = 1:6482 = 95. RUTH's VID holds `*0R0` at
9:FF95: 'R' = 82 gives 95. This explains the four bytes the ledger's catalogue notes call UNKNOWN.
INFERENCE: the result is an octane number.

### 5.6 The gear-indexed block's sensor entries (t81_*, t83_tft_*, t87_fn_52d8, ax2_*)

- 1:5546 and 1:5572 (8:4189): row = filtered TP above closed (0x12B6), column = engine speed word
  0x1290 (rpm x 4; 11990 at 3000 rpm in run 4). FACT.
- 1:530E, 1:5F8F and 1:6F48 take byte 0x102D = high byte of 4 x [0x118E] x [0x12A0]
  (0:ADCF-0:ADE7), the filtered vehicle speed times a ratio word. What 0x12A0 holds was not read.
- 1:6EEC takes byte 0x1693, a position between two limits (9:6021-9:6051); the word 0x1022 it
  places was not read.
- 1:6884 and 1:68A4 (9:5CAB): on a change of the commanded gear code against the current one, the
  function of fluid temperature loads the 1/8 s down-timer 0x1778. The codes never differ on RUTH.
- 1:52D8 (8:C3EE): needs the gear code above 4. Automatic only.

### 5.7 The EVAP axes (ax_2db0, ax_2d98)

0x1442 is the filtered fuel level (section 2). 0x143C is the largest [0x02D6] of the EVAP test
(8:8657-8:8661); 0x02D6 is written at 9:8B87 in the purge task and was not traced.

### 5.8 Timers and the other axes

**The timer list (FACT).** 0:7234-0:728F turns the elapsed master-timer ticks into three
increments: R3C in 1/1024 s (ticks x 128 / [Ree] = 23437), R28 in 1/8 s, R2A in 1 s. 0:729D-0:7323
walks the list 1:8394 over the timers from 0x16B8 up: flags bit 1 = word (else signed byte), bit 5 =
1/1024 s, bit 6 = 1/8 s, else 1 s; bit 0 = a condition descriptor (flags, mask, address) per timer,
bit 3 of its flags = count while the masked byte is zero, bit 2 = count down. `ruth_timers.py`
prints all 225. The ones this note uses:

| Timer | Unit | Counts while |
|---|---|---|
| Rc8 (kept in 0x17CE during the walk) | 1 s | R5F bit 7 (crank) clear |
| 0x17DE | 1 s | R5F bit 2 (underspeed) clear |
| 0x173A (word) | 1/8 s | R5F bit 7 clear |
| 0x171A (word) | 1/1024 s | R73 bit 5 (A/C not allowed) |
| 0x171C (word) | 1/1024 s | R71 bit 6 (A/C allowed) |
| 0x179C (word) | 1 s | R78 bit 6 |
| 0x1784 | 1/8 s | R5F bit 6 |
| 0x17D8 | 1 s | 0x148C bit 7 (idle-air fault) |
| 0x172E, 0x1730, 0x1732, 0x1734 (words) | 1/8 s, down | always (monitor hold-offs) |
| 0x1778 | 1/8 s, down | always |

This answers the README's open "units of Rc8, 0x17DE, 0x173A, 0x174E, 0x1722".

Other axes: 0x1316 equals the load 0x1314 because 1:3E1C = 01 (8:3021-8:304D); 0x02D0 is the PIP
count since start (0:29B1); 0x1164 is an inferred exhaust temperature (0:91A8-0:91D0, INFERENCE);
0x12BE is the throttle's rise over its filtered value (0:AD95-0:ADB6), not a slip.

### 5.9 Count

| | FACT | INFERENCE | Still open |
|---|---|---|---|
| Axes (19) | 11: ax_3226, ax_2320_16, ax_35d6, ax_3e4a, ax_21cc_16, ax_3b5c, ax2_idx6/8/10, b3_tmr6, b3_slip7 | 6: ax_2db0, ax_323e, ax_63da, ax2_530e, ax2_5f8f, ax2_6f48 | 2: ax_2d98 (0x02D6), ax2_6eec (0x1022) |
| Functions (37) | 11: ad5_transfer, f_3b90, f_3dfe, f_3e0a, t81_row_55aa, t81_col_55aa, t16_rpm, t18_rpm_a, t18_rpm_b, t83_ect, t5_fn_7858 | 24: maf (unit), the six task 44 scalers, ad12_transfer, the three 0x102D scalers, t83_tft_a/b, t12_fn_77f0, the ten t39 entries | 2: t87_fn_52d8 (what 0x13AE bits 3 and 2 do), t81_1693_row (0x1022) |
| Tables (10) | 0 | 10: three task 44 tables, seven misfire tables | 0 |
| **66** | **22** | **40** | **4** |

FACT here means the input, the output and the gate are read from code and, where a run reaches
the entry, the run agrees. INFERENCE entries have a FACT mechanism and an inferred role name; each
note says which. The ledger's `label` field still describes the layout.

## 6. Dashboard RAM

| Reading | RAM | Scale | Label | Evidence |
|---|---|---|---|---|
| RPM | word 0x0176 (R77) | 0.25 rpm | FACT | run 4: 2789 at 697.4 rpm, 12000 at 3000 |
| Engine speed copy | word 0x1290 | 0.25 rpm | FACT | run 4: 2779, 11990 |
| Load | word 0x1314 | 1 / 32768 | FACT path, INFERENCE scale | charge 0x0198 x 32768 / 1:3004 (8:2EBA); run 4: 8528 at idle (24 kPa), 18625 at 55 kPa |
| ECT | byte Rc5, signed | 2 °F | FACT | runs 1, 2, 4 |
| ACT | byte Rc6, signed | 2 °F | FACT | runs 1, 4 |
| Start-up ECT | byte 0x02DF, signed | 2 °F | FACT | 8:398C; run 2: 9 |
| Spark advance | word 0x121E, signed | 0.25 ° | FACT | run 4: 70 at 17.3 ° fired, 112 at 28.0 ° |
| Injector pulse width | words 0x1208 (cylinders 1-3), 0x120A (4-6) | 12.8 us | FACT to 1 % | run 5: word 429, pulses 1019 to 1049 timer ticks of 5.333 us (5.43 to 5.59 ms); 429 x 12.8 us = 5.49 ms |
| Lambda, bank 1 and 2 | words 0x120C, 0x120E | 1 / 32768 | INFERENCE (trace-1: reset to 0x8000) | run 4: 31612 and 31699 at idle in closed loop |
| Open loop | byte R60 bit 4, set = open loop | flag | FACT (v5r section 2.7) | run 4: R60 = 0x00 after 100 s |
| Supply volts | word 0x1238; byte 0x1239 | 1 / 4096 V; 1 / 16 V | FACT | run 4: 58240 and 227 at 14.2 V |
| MAF flow | word 0x1312 | 0.1 kg/h | INFERENCE (section 4.7) | run 4 |
| Air flow from charge | word 0x0170 (R71) | not traced | FACT path | section 5.1 |
| TP above closed | word 0x017A (R7B) | raw | FACT path | run 4: 0 at idle, 18560 at 40 % |
| Vehicle speed | word 0x1018, byte 0x1019 | INFERENCE: 0.5 mph per byte count | not confirmed | not driven by the plant; section 5.4 |
| Engine speed per road speed | byte 0x100F | INFERENCE: rpm per mph | not confirmed | 8:3D30 |
| Idle-air duty | byte R9A | 1 / 255 | FACT (v5r) | run 4: 65 at idle |
| Crank, underspeed | R5F bit 7, R5F bit 2 | flags | FACT (v5r) | |
| Closed throttle | Rca bit 7 | flag | INFERENCE | Rca = 0xFF at idle, 0x00 at 40 % (run 4) |
| Drive (in gear) | R73 bit 4 | flag | FACT path | 9:65FD-9:667B |

## Proposed new entries

For the lead to merge; nothing here is in the ledger. `device_select` renumbers the device
channels, so `signal.isc` must move to channel 7 in the same change.

```toml
[ram.rpmx4]
name   = "RPM"
addr   = "0x0176"
width  = "word"
signed = false
scale  = 0.25
unit   = "rpm"
label  = "FACT"
src    = "research/05-hardware-io/ataff-definition/r2-io-monitors.md section 6: written 8:4C88; run 4 reads 2789 at 697.4 rpm and 12000 at 3000 rpm"

[ram.ect]
name   = "ECT"
addr   = "0x00C5"
width  = "byte"
signed = true
scale  = 2
unit   = "°F"
label  = "FACT"
src    = "r2-io-monitors.md section 6: runs 1, 2 and 4 (96 at 89.6 °C, 100 at 93.5 °C)"

[ram.act]
name   = "ACT"
addr   = "0x00C6"
width  = "byte"
signed = true
scale  = 2
unit   = "°F"
label  = "FACT"
src    = "r2-io-monitors.md section 6: runs 1 and 4 (56 at 45.3 °C, 52 at 40.4 °C)"

[ram.spark]
name   = "Spark advance"
addr   = "0x121E"
width  = "word"
signed = true
scale  = 0.25
unit   = "°"
label  = "FACT"
src    = "ATAFF-v5r.md section 2.2 (0:3048); r2-io-monitors.md section 6: run 4 reads 70 at 17.3 ° fired and 112 at 28.0 °"

[ram.pw1]
name   = "Fuel pulse width, cylinders 1-3"
addr   = "0x1208"
width  = "word"
signed = false
scale  = 0.0128
unit   = "ms"
label  = "FACT"
src    = "r2-io-monitors.md section 6: run 5, word 429 against injector pulses of 5.43 to 5.59 ms; the 12.8 us unit is from the run, to 1 %"

[ram.pw2]
name   = "Fuel pulse width, cylinders 4-6"
addr   = "0x120A"
width  = "word"
signed = false
scale  = 0.0128
unit   = "ms"
label  = "FACT"
src    = "as ram.pw1"

[ram.lambse1]
name   = "Lambda, bank 1"
addr   = "0x120C"
width  = "word"
signed = false
scale  = 0.000030517578125
unit   = "lambda"
label  = "INFERENCE"
src    = "trace-1.md (limit cycle 8:5420, reset to 0x8000 at 8:53FE); r2-io-monitors.md section 6: run 4 reads 31612 in closed loop. R3 owns the chain"

[ram.lambse2]
name   = "Lambda, bank 2"
addr   = "0x120E"
width  = "word"
signed = false
scale  = 0.000030517578125
unit   = "lambda"
label  = "INFERENCE"
src    = "as ram.lambse1"

[ram.open_loop]
name  = "Open loop"
addr  = "0x0060"
bit   = 4
label = "FACT"
src   = "ATAFF-v5r.md section 2.7 (9:7124, 9:7161): set = open loop; a `closed_loop` reading needs the inverse"

[ram.vbat]
name   = "Supply volts"
addr   = "0x1238"
width  = "word"
signed = false
scale  = 0.000244140625
unit   = "V"
label  = "FACT"
src    = "r2-io-monitors.md section 6: 8:3F4F-8:3F7C; run 4 reads 58240 at 14.2 V"

[ram.maf]
name   = "MAF flow"
addr   = "0x1312"
width  = "word"
signed = false
scale  = 0.1
unit   = "kg/h"
label  = "INFERENCE"
src    = "r2-io-monitors.md section 4.7: output of 1:22A8 (8:32DF); the unit is the curve's INFERENCE"

[ram.load]
name   = "Load"
addr   = "0x1314"
width  = "word"
signed = false
scale  = 0.000030517578125
unit   = ""
label  = "INFERENCE"
src    = "r2-io-monitors.md section 6: air charge 0x0198 x 32768 / 1:3004 (8:2EBA-8:2EC9)"

[ram.vss]
name   = "Vehicle speed"
addr   = "0x1019"
width  = "byte"
signed = false
scale  = 0.5
unit   = "mph"
label  = "INFERENCE"
src    = "r2-io-monitors.md section 5.4: high byte of the filtered word 0x1018 (8:3CDC-8:3CEC); 0.5 mph per count from the per-gear breakpoints of task 39; not confirmed by a run"

[scalar.monitor_mask]
name      = "OBD monitor enable mask"
addr      = "1:0x6816"
width     = "byte"
signed    = false
scale     = 1
unit      = ""
reference = 18
label     = "FACT"
src       = "r2-io-monitors.md section 4.1: read at 8:7564; bit 0 catalyst, 1 component tests, 2 EVAP, 4 fuel system, 5 HO2S, 6 EGR, 7 misfire (names INFERENCE)"

[scalar.misfire_path]
name      = "Misfire detection path"
addr      = "1:0x64B4"
width     = "byte"
signed    = false
scale     = 1
unit      = ""
reference = 1
label     = "FACT"
src       = "r2-io-monitors.md section 4.2: read at 9:3164 and 0:28D5; non-zero = the chip behind the expander"

[scalar.ac_pressure_switch]
name      = "A/C pressure switch on A/D channel 5"
addr      = "1:0x373A"
width     = "byte"
signed    = false
scale     = 1
unit      = ""
reference = 1
label     = "FACT"
src       = "r2-io-monitors.md section 3.4: read at 0:AC58"

[scalar.psp_switch]
name      = "Power-steering pressure switch on A/D channel 6"
addr      = "1:0x36F0"
width     = "byte"
signed    = false
scale     = 1
unit      = ""
reference = 1
label     = "FACT"
src       = "r2-io-monitors.md section 2: read at 8:42AF; 1:36F1 = 00 leaves the sensor path off"

[scalar.secondary_air]
name      = "Secondary air fitted"
addr      = "1:0x3851"
width     = "byte"
signed    = false
scale     = 1
unit      = ""
reference = 0
label     = "FACT"
src       = "r2-io-monitors.md section 5.2: read at 8:29CA and 8:2A1A"

[readings]
rpm         = "ram.rpmx4"
ect_f       = "ram.ect"
act_f       = "ram.act"
vbat        = "ram.vbat"
maf         = "ram.maf"
spark_adv   = "ram.spark"
pw_ms       = "ram.pw1"
lambse1     = "ram.lambse1"
lambse2     = "ram.lambse2"
# closed_loop: R60 bit 4 is the open-loop flag (ram.open_loop); cranking and underspeed are R5F bits 7 and 2 (ATAFF-v5r)

[machine]
device_select = { v = ["0x0C82 select 0x0C8B codes 0xFE 0xFD 0xFB 0xF7 0x7F odd 0xDF"], label = "FACT", src = "r2-io-monitors.md section 3.1: loop A 0:2414-0:2485 with the codes at 1:7CBD, loop B 0:26FE-0:276B under 0xDF with 1 or 2 in the odd byte" }
captures      = { v = ["0x0C2C periods 1 count_hz 900000"], label = "INFERENCE", src = "r2-io-monitors.md section 2: stamp 0x0C2C and period 0x0C2E/0x0C2F read at 0:239B-0:23CB; the code scales the period by 1:85CA = 1/4.8 into master-timer ticks of 187,500 per second (1:85AA)" }

[signals]
vss      = { pin = "cap:0x0C2C", display = "VSS", label = "INFERENCE", src = "r2-io-monitors.md section 2: period into 0x1200 (0:23CD-0:2407); P0500 at 8:4116" }
isc      = { pin = "dev:0x0C82.7", display = "ISC", label = "FACT", src = "as today, renumbered by device_select: select 0xDF with 2 in the odd byte is channel 5 + 2" }
egr      = { pin = "dev:0x0C82.6", display = "EVR", label = "INFERENCE", src = "r2-io-monitors.md section 3.1: R99 = R69 x 255 x 2 >> 16 (0:7515-0:7520) under select 0xDF with 1 in the odd byte" }
mil      = { pin = "dev:0x0C82.0.3", display = "MIL", label = "INFERENCE", src = "r2-io-monitors.md section 3.1: R9B bit 3 (8:7742-8:77CF, 8:7CB7)" }
fan_low  = { pin = "dev:0x0C82.0.2", display = "FAN1", label = "INFERENCE", src = "r2-io-monitors.md sections 3.1 and 3.4: R9B bit 2 (8:CF2B-8:CF44), P1474" }
fan_high = { pin = "dev:0x0C82.3.3", display = "FAN2", label = "INFERENCE", src = "r2-io-monitors.md sections 3.1 and 3.4: R9E bit 3 (8:CF47-8:CF58), P1479" }
imrc     = { pin = "dev:0x0C82.1.3", display = "IMRC", label = "INFERENCE", src = "r2-io-monitors.md section 3.1: R9C bit 3 (8:F013-8:F02C), P1520" }
ac_cut   = { pin = "dev:0x0C82.3.2", display = "WAC", label = "INFERENCE", src = "r2-io-monitors.md sections 3.1 and 3.3: R9E bit 2, set while the clutch is not commanded (8:CCE0-8:CCF9), P1460" }
evap     = { pin = "dev:0x0C82.3.4", display = "CV", label = "INFERENCE", src = "r2-io-monitors.md section 3.1: R9E bit 4 pulsed in software from duty word 0x1400 (9:8BB2, 0:21E0-0:2214)" }
purge    = { pin = "dco:2", display = "CANP", label = "INFERENCE", src = "r2-io-monitors.md section 3.5: duty word 0x1112 through 8:E0BD (9:8BA5)" }
heater1  = { pin = "dev:0x0C82.4.0", display = "HTR1", label = "INFERENCE", src = "r2-io-monitors.md section 3.1: R9F bits 0-3 from 0x157A (0:6864-0:6876); which sensor each bit heats is not traced" }
heater2  = { pin = "dev:0x0C82.4.1", display = "HTR2", label = "INFERENCE", src = "as heater1" }
acp      = { pin = "ad:5", display = "ACP", label = "INFERENCE", src = "r2-io-monitors.md sections 2 and 3.4: A/C pressure switch read at 0:AC5E; rest level high" }
psp      = { pin = "ad:6", display = "PSP", label = "INFERENCE", src = "r2-io-monitors.md section 2: power-steering pressure switch read at 8:4460; rest level low" }
dpfe     = { pin = "ad:7", display = "DPFE", label = "INFERENCE", src = "r2-io-monitors.md section 2: 9:690A-9:6983 into 0x133A" }
imrc_mon = { pin = "ad:13", display = "IMRCM", label = "INFERENCE", src = "r2-io-monitors.md section 2: 8:EF60, P1516/P1518" }
purge_mon = { pin = "ad:15", display = "CANPM", label = "INFERENCE", src = "r2-io-monitors.md section 2: 9:8428, P0443" }
knock    = { pin = "ext:6", display = "KS", label = "INFERENCE", src = "ATAFF-v4r.md section 2: 8:E315-8:E35C, P0325/P0326" }
```

The fuel pump (device words 0x0C48/0x0C4C), the fuel pump monitor (port 0x0F30 bit 0), the brake
and A/C demand inputs (expander LSSI B bits 3 and 4) and the fuel level (ext:15, ext:17) have no
entry above because the pin kinds for them are R4's choice.

## Still open

ROM-decidable, not read in this pass:

- What sets 0x03CB bit 0 and what the HSO6 burst drives (0:2270); the command table at 9:305E.
- A/D channels 4 and 11 (switch-type reads at 8:414E and 8:344C); monitor mask bit 3; the reader
  of 1:6817; R9D bit 4; DCO3's role; whether the cam-timing loop behind 0x0C40/0x0C44 ever runs.
- Words 0x02D6 (purge task 9:8B87), 0x1022 and 0x12A0 (gear-indexed block), 0x13AE bits 3 and 2.
- The pulses per mile of the speed input (8:92B4, 1:4F97 = 4), and so the units of 0x1018.
- The MAF flow unit and the charge word's unit (section 4.7).
- Which bit of R9F heats which sensor; the malfunction lamp's request chain behind R28 bit 7 (8:7755-8:77B2).
- What the expander device at commands 0xED/0xFA/0xA9 answers (the misfire chip), and the
  engine-off timer behind command 0x65 (8:2312). Both touch R3's expander model; noted, not traced.
- The status bytes 0x163D-0x164C built at 0:4BC1-0:4D4A pack the inputs and read-backs above into
  diagnostic data for the link. That is R3's companion work; noted only.

Hardware, UNKNOWN: what each driver channel is wired to (the names above come from fault codes
and control logic), the 0x0C00 device's part, the sensors' transfer curves outside the ROM.

### Plant inputs R4 must add

| Input | Pin | Needed level or behaviour | Why |
|---|---|---|---|
| A/C pressure switch | ad:5 | rest high (above 0x8000; a real open switch) | at 512 counts both fans are forced on (run 6) |
| Power-steering pressure switch | ad:6 | rest low (at or below 0x0200), high while steering | at 512 counts R57 bit 4 reports a steering load to the idle and A/C logic |
| Vehicle speed | cap:0x0C2C, 900 kHz count | pulses from road speed | 0x1018 stays 0: task 39, the gear-indexed block, the fans' speed terms and the drive flag never see the car move; P0500 pending on a dyno hold (run 3) |
| Fuel pump monitor | port 0x0F30 bit 0 | high while the pump duty 0x02E8 is on | P0231 stored (run 3) |
| Intake-runner monitor | ad:13 | follows R9C bit 3 (windows 1:2376-1:237A) | P1518 pending; channels 13 to 15 read 0 in the module today |
| Purge-valve monitor | ad:15 | high with the valve off, low when on (0x141C/0x141E) | P0443 pending |
| EGR pressure feedback | ad:7 | rest voltage plus a rise with R99 | the EGR loop integrates against 512 counts |
| Misfire chip | expander commands 0xED/0xFA/0xA9 with the LSSI D echo | answers of the device | P1309 pending; with R3's expander model |
| Engine-off timer | expander command 0x65 at boot | minutes since key-off | task 44's hot-restart factor stays 0 |
| A/C demand, brake | expander LSSI B bits 4 and 3 | switches | `t16_rpm` and the A/C path are never reached; brake tests |
| Fuel level | ext:15, ext:17 | a level and its reference | P0460 path; the EVAP table's row |
| Fuel tank pressure | ad:1 | rest value of fn 1:2D5C | EVAP monitor (off by the mask) |
| Heater current | ad:12 | a current per heater | heater monitor (off by the mask) |
| Clutch or range | ad:2 | not read on this calibration | none needed |
