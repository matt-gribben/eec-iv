# ATAFF (RUTH) define stage, batch "transmission-idle-and-other": trace 2

Evidence for `definitions-draft.toml` (same folder). Static only: listing lines of the 8065 image RUTH.bin; no run. Labels: FACT = bytes or a traced code path,
INFERENCE = reason given, UNKNOWN = hardware the code cannot show. Each entry line gives the census row, the entry id(s), the call site(s) and
routine, the background task, the input and its writer, and where the result goes. Census rows: 187; entries: 280 (arrays expanded to members).

## 0. Shared inputs, gear coding and index axes

Static trace of RUTH.bin (bank 1 = calibration; code banks 0, 8, 9); nothing was run. Listing: census/dis/smart{0,8,9}.txt.
RAM addresses of [Rxx+off] operands were resolved with the instruction's long/short index bit (b2/res.py); where a note keeps the
bracket form, it was not resolved.

Inputs (label in brackets):
- 0x0176 R77: rpm x 4 [INFERENCE, rom-scout report: R77 = K / PIP period, K for 6 cylinders = 15,000,000 at 5.33 us ticks].
- 0x017A R7B = R79 - R7D, clamped at 0 (8:4868-4870) [FACT]: TP above its closed-throttle value [INFERENCE, as GUFB axis tp_maf]. 0x017B is its high byte [FACT].
- 0x13DC = R7B/2 - filtered R7B/2 (9:6344-6366) [FACT]: a TP rate [INFERENCE].
- 0x1290 [Re2+10] (8:91CE-9204) = 2 x [Ree+30..32] (45,000,000) / (filtered PIP period [0x13D8] x cylinder byte [Rf6+38] = 6), filtered by 8:27A4 [FACT].
  2 x 45 M / (6 P) = 15 M / P = rpm x 4, the same unit as R77 [INFERENCE]; breakpoints on it are round in rpm x 4 (0x2EE0 = 3000 rpm, 0x07D0 = 500 rpm).
- 0x1294 [Re2+14] (8:92B4-92FD): Q = 2 x 45 M / ([0x1200] x [Rfc+41] = 4) (8:93F8); Q >> 1 to [0x129A] (8:92C1-92C8), filtered into 0x1294 [FACT].
  [0x1200] is written at 0:2407 from the counter word at 0x0C2C (I/O companion) [FACT]. R32, the second speed in the ratio below, is Q x [Rfc+52] (0x8000) / 65536 = Q / 2 (8:92CC), the same scale [FACT].
  Read as turbine speed in rpm x 4 [INFERENCE: breakpoints on it are round in rpm x 4 (22000, 20000, 16000, 8000), and with engine speed it forms the ratio below].
- 0x12AC [Re2+2C] = (R32 x 16384) / R26 (8:93E5-93F2), R26 = engine speed, R32 = the second speed [FACT]; R26 - R32 is the slip (8:93A5) [FACT].
- 0x12B0 [Re2+30] (8:C886-8:C8E6): filtered [0x14D0] = fn 1:20C6 of A/D channel 0 (0x0364; channel table 1:7B85: 00 64 03) [FACT].
  Channel 0 is the transmission fluid temperature sensor [INFERENCE: the routine that follows (8:C72D) handles P0712/P0713/P1711, the TFT codes, rom-scout dtc-sites-all.txt]. Unit °F x 8 (thermistor curve, section 1) [INFERENCE].
  ECT fallback: 8:389A-38B6 copies 0x12B0 (clipped at 0x7F0, << 4, high byte) into Rc5 in one fault branch, which makes Rc5 = °F / 2, i.e. ECT at 2 °F per count [INFERENCE].
- 0x1280 [Re2] (8:C8A2-C8B2): sum of [0x12B0] >> 3 over the first 8 passes after [Rea+4A] passes [Rfa+44], counted in [Re6+54] [FACT]: the TFT at start [INFERENCE].
- 0x1288 [Re2+8] = copy of 0x1290 at 0:A1F7 (R87 bit 2) [FACT].
- 0x102D [Rde+AD] (0:ADCF-ADE7) = high byte of 4 x [0x118E] x [0x12A0], 0xFF when it overflows [FACT]. [0x118E] is filtered at 8:3CFC; [0x12A0] is copied from [Rd6+7A] at 8:BFE6. Meaning: not traced yet.
- 0x1314 load (8:2EC9) [FACT]; 1/32768 per count [INFERENCE: the EGR row breakpoints come out 0.1-0.8].
- 0x0170 R71 air per intake event (8:2EB7) [FACT, census]. Rc5 ECT, Rc6 ACT, signed bytes, 2 °F per count [INFERENCE].

Gear byte 0x12CB ([Re2+4B]): compared with 2, 4, 6, 8 (0:AA29, 0:AA4C, 8:9689, 8:9DDA, 8:A8E0, 8:A8FF) and indexed as ([g] - 2) >> 1 (0:AAE5, 8:A6C0) [FACT];
gear n is coded 2n [INFERENCE]. Its writer was not found by the direct xref (no stb to [Re2+4B]; 8:9B5F passes 0x12CA to 8:ADC1).
Task 81 (8:914E) runs from the task table on every pass with no calibration test at its head (8:914E-919F) [FACT]. Of the 21 readers of the
transmission-type byte [Rf6+16] (1:36F4 = 02) in the listing, one is in task 81's static call tree (128 routines, rebuilt with the census/py/cg.py method):
8:4992 in 8:4958 (8:48A0 -> 8:492A), a DTC test that sets the code with args 48 0A only when the byte is 3 and otherwise clears it [FACT]. None of the
lookup routines of this batch is gated by it, so these lookups are made in RUTH whatever gearbox is fitted [FACT]; whether their outputs drive anything on a
manual car was not traced.
Register-entry signs: 8:26C1 and 8:2724 clear R6E bits 5 and 4 on exit (8:2705/2708, 8:2766/2769), so a sign set by `orb R6e` before one call does not carry
to the next; x/y_signed of every register-entry member comes from the `orb R6e,20/10` before its own call [FACT].

Index axes ax2_idx6/8/10 (FACT): integer row/column numbers, used where the normaliser is flat (one cell reached), fed by an untraced value, or
inverts to repeated breakpoints. Axes built from a normaliser (INFERENCE) invert it at each integer index (on a flat run, the end next to the rise).


## 1. Thermistor transfer 1:20C6 (tasks 5, 6, 82)

- **1:20C6** -> thermistor. Calls 8:35ED,8:37BF,8:C71C (routine 8:35C4,8:37BA,8:C71B, task 5@8:37ba,6@8:33f8,82@8:ca72). Input: A/D word of the sensor (0x036E = channel 8 on the ECT path 8:37BB, 0x0370 = channel 9 on the ACT path 8:35E9, 0x0364 = channel 0 at 8:C71C). Three callers: 8:37BF (task 5, input [0x036E] = A/D channel 8, result asrw 3 to [0x14CC]; the same routine writes Rc5, ECT, at 8:38B6-38F4), 8:35ED (task 6, [0x0370] = channel 9, asrw 3 to [0x14C8]; the routine writes Rc6, ACT, at 8:3677-36E0), 8:C71C (task 82, [0x0364] = channel 0, stored unshifted to [0x14D0], filtered into 0x12B0). Y x 1/8 reads as °F: about 90 °F at mid-scale and 213 °F at 0.46 V (INFERENCE, Ford ECT sensor curve, general knowledge). [traced]

## 2. EGR, task 50 (8:5C0E)

8:5C0E: EGR enable logic, then desired EGR. Wrapper 8:5DD1 looks up two 10-column 8.8 tables at column [0x1344] (fn 1:2208 of RPM, task 13 8:4D6E) and row Rbf
(fn 1:2224 of load, 8:5CFD) and adds the second table x |[Rfa+500] - [0x1454]| / 2 >> 8 to the first [FACT]. Pair 1 = 1:499A + 1:2C5B (8:5D17), result x [0x123B] >> 7;
pair 2 = 1:49EA + 1:2CAB (8:5D32), result x fn 1:4970([0x089B]) >> 7; sum x fn 1:4964(ECT) x fn 1:497C(ACT) x fn 1:4986([0x0A7E]) (not in this batch),
capped by fn 1:4ACC([0x0264]), x [Rfa+18] + [Rfa+19], into byte [0x133E] (8:5DB4) [FACT]. 8:5DB8-5DCC: R71 x D / (800 - D) into [0x1326] [FACT], read by
9:699F and fn 1:4A9C at 9:6A52. EGR because: the structure is GUFB's EGR (sea-level/altitude tables, ECT and ACT multipliers, WOT cut-out, start delay;
GUFB table.egr_sea, function.egr_ect, function.egr_act) and P0400 is set in the image (rom-scout) [INFERENCE]. R59 bit 6 set means EGR is computed (8:5CE9);
8:5C6C-5CC5 clear it (EGR off) for: closed throttle (Rca bit 7), 0x0744 bit 1 (TP cut-out, 1:386E), timer [0x1788] not above fn 1:4AE4 x 8, and other flags.

- **1:2208** -> egr_rpm_col. Calls 8:4D6F (routine 8:4D6E, task 13@8:4d6e). Input: 0x0176 (R77, written 8:4C88; rpm x 4). Task 13 (8:4D6E) stores Y in [0x1344]; the EGR wrapper 8:5DD1 uses it as the 8.8 column of both table pairs. Normaliser of axis ax2_egr_rpm. [traced]
- **1:2224** -> egr_load_row. Calls 8:5CFD (routine 8:5C0E, task 50@8:5c0e). Input: 0x1314 ([Re4+94], written 8:2EC9). 8:5CFD: Y to Rbf, the 8.8 row of both table pairs at 8:5DD1. Normaliser of axis ax2_egr_load. [traced]
- **1:2C5B** -> egr_alt_adder. Calls 8:5D17 (routine 8:5C0E, task 50@8:5c0e). 8:5DD1 second lookup: cell x |[Rfa+500] - [0x1454]| / 2 >> 8 added to (or, for a negative difference, taken from) the base cell of 1:499A. All 80 cells are 0 in RUTH. INFERENCE: [0x1454] is BP, so this is an altitude correction. [traced]
- **1:2CAB** -> egr2_alt_adder. Calls 8:5D32 (routine 8:5C0E, task 50@8:5c0e). As 1:2C5B for the second table pair (8:5D32). All cells 0 in RUTH. [traced]
- **1:386E** -> egr_tp_cutout. Calls 8:5C38 (routine 8:5C0E, task 50@8:5c0e). Input: 0x0176 (R77, written 8:4C88; rpm x 4). 8:5C38: TP above closed above Y + [Rf6+46] sets bit 1 of 0x0744, below Y clears it; with the bit set R59 bit 6 is cleared and EGR is off (8:5C8A). Flat 32000 in RUTH. Same role as the WOT test of GUFB EGR (INFERENCE). [traced]
- **1:4964** -> egr_ect. Calls 8:5D40 (routine 8:5C0E, task 50@8:5c0e). Input: 0x00C5 (Rc5, signed byte). 8:5D40: Y x ACT multiplier (ml2b 8:5D51) x the EGR sum. Same role as GUFB function.egr_ect (0x98E2). EGR off below 60 °F, full from 100 °F (with ECT at 2 °F per count, INFERENCE). [traced]
- **1:4970** -> egr_second_weight. Calls 8:5D34 (routine 8:5C0E, task 50@8:5c0e). Input: 0x089B ([Rd8+1B], written 8:229C from [Rf6+A7] under an RPM window). 8:5D34: Y x the second EGR table cell (8:5D3B, 5E25 = signed product >> 7). Y = 128 (1.0) only for X 0xC0-0xD8. What 0x089B holds: not traced yet. [traced]
- **1:497C** -> egr_act. Calls 8:5D4A (routine 8:5C0E, task 50@8:5c0e). Input: 0x00C6 (Rc6, signed byte). 8:5D4A: Y x the ECT multiplier (8:5D51). Same role as GUFB function.egr_act (0x991C). [traced]
- **1:499A** -> egr_base. Calls 8:5D17 (routine 8:5C0E, task 50@8:5c0e). 8:5D17: wrapper 8:5DD1 (R3C = Rfa+176, 10 columns, 8.8) with the altitude adder 1:2C5B; result x [0x123B]/128 (8:5D1D, scall 5E25), added to the second-table term, then x ECT mult x ACT mult, capped, scaled by [Rfa+18]/[Rfa+19] into the desired-EGR byte [0x133E] (8:5DB4). 8:5DB8-5DCC turn it into an EGR mass R71 x D / (800 - D) into [0x1326]; so D is in 1/8 % (INFERENCE from 800 = 100 %). Cell unit before those factors: not traced. [traced]
- **1:49EA** -> egr_second. Calls 8:5D32 (routine 8:5C0E, task 50@8:5c0e). 8:5D32: same wrapper with 1:2CAB; result x fn 1:4970([0x089B])/128 and added to the base-table term (8:5D3D). [traced]
- **1:4AE4** -> egr_start_delay. Calls 8:5C2D (routine 8:5C0E, task 50@8:5c0e). Input: R42 = blend of signed bytes [0x02DF] and [0x122C] by [Rf6+48] (8:5C1E-5C2A, routine 8:27B2). 8:5C2D: Y to [0x139F]; 8:5CB0-5CBB leave R59 bit 6 clear (EGR off; set = EGR computed, 8:5CE9) while the timer [0x1788] (cleared in crank, 8:5C11) is below Y x 8. Timer rate not traced. [traced]

## 3. Crank exit, underspeed and the Rca TP mode (tasks 2, 8)

- **1:2AF4** -> underspeed_rpm_ect. Calls 8:2904 (routine 8:28A1, task 2@8:28a1). Input: 0x00C5 (Rc5, signed byte). 8:2904 (task 2, running): RPM x 4 below Y sets R5F bit 2 (underspeed); it clears above Y + [Rfa+12] (8:290A-2922). 420 rpm hot, 360 rpm cold. [traced]
- **1:492A** -> run_rpm_ect. Calls 8:28A7 (routine 8:28A1, task 2@8:28a1). Input: 0x00C5 (Rc5, signed byte). 8:28A7 (task 2): X = ECT (ldsbw R46,Rc5), Y to Rbb; with crank mode R5F bit 7 set, RPM x 4 above Rbb (and [0x02DE] counts) ends cranking (8:28B3-28CB). 300 rpm hot, 360 rpm cold. [traced]
- **1:494C** -> tp_rpm_threshold. Calls 8:2948 (routine 8:292A, task 8@8:292a). Input: 0x0176 (R77, written 8:4C88; rpm x 4). 8:2948 (task 8): TP above closed above Y + [Rfa+C] sets Rca = 1 and R54 bit 0 (8:2962); at or below Y clears Rca. Flat 32000 in RUTH. Role of Rca = 1 (part/wide-open throttle mode): not traced yet. [traced]

## 4. Task 69: purge (9:82D2) and 9:8649

9:82D2 follows the DTC call at 9:82AF (P0443, purge, per rom-scout dtc-sites) and is gated by ECT between [Rf6+A8] and [Rf6+A9] and timers [FACT]; read as canister
purge [INFERENCE]. 9:8649 shares task 69 and uses air per event, RPM and word 0x0264; its outputs (0x02D8, 0x1514, 0x1516, 0x16A6, 0x151C/0x151E) were not followed.
rom-scout: duty channel 4 of the 0x0F40 companion is fed from 0x1212 at 9:8B70-8BAC, in the same task.

- **1:4B96** -> purge_mult_17dd. Calls 9:831D (routine 9:82D2, task 69@8:f206). Input: 0x17DD ([Rec+5D]). 9:831D: Y x fn 1:4BC6 (ml2b, shl 1). Flat 0 in RUTH. What 0x17DD counts: not traced yet. [traced]
- **1:4BA2** -> purge_mult_1781. Calls 9:832C (routine 9:82D2, task 69@8:f206). Input: 0x1781 ([Rec+1], cleared at 9:8348 when purge stops). 9:832C: Y x the previous product. 0x1781 is cleared when purge stops (INFERENCE: time since purge start). [traced]
- **1:4BAE** -> purge_act. Calls 9:8358 (routine 9:82D2, task 69@8:f206). Input: 0x00C6 (Rc6, signed byte). 9:8358: X = ACT (ldsbw R28,Rc6), Y compared with [0x120C]/[0x120E] (9:836B-8374). Flat 39322 in RUTH. [traced]
- **1:4BC6** -> purge_air. Calls 9:830C (routine 9:82D2, task 69@8:f206). Input: 0x0170 (R71, written 8:2EB7). 9:830C, run when ECT is inside [Rf6+A8]/[Rf6+A9] and timers pass (9:82D7-8302): Y = 0 ends purge (R6F bit 6 clear, 9:8343); else Y x fn 1:4B96 x fn 1:4BA2. Flat 0 in RUTH. INFERENCE purge: the routine follows the P0443 site 9:82AF. [traced]
- **1:4BDE** -> t69_rpm_col. Calls 9:8828,9:8AAF (routine 9:8649, task 69@8:f206). Input: 0x0176 (R77, written 8:4C88; rpm x 4). 9:8828 and 9:8AAF: Y = 8.8 column of 1:4CCE. Flat 0 in RUTH, so only column 0 is read. [traced]
- **1:4BFE** -> t69_row_264. Calls 9:8834,9:8ABB (routine 9:8649, task 69@8:f206). Input: 0x0264 ([Rd2+E4], written 8:301D). 9:8834 and 9:8ABB: Y = 8.8 row of 1:4CCE. Flat 0 in RUTH. [traced]
- **1:4C1E** -> t69_fn_4c1e. Calls 9:8933 (routine 9:8649, task 69@8:f206). Input: 0x0170 (R71, written 8:2EB7). 9:8933: Y to [0x1514]. Role: not traced yet. [role not traced yet]
- **1:4C3A** -> t69_fn_4c3a. Calls 9:8940 (routine 9:8649, task 69@8:f206). Input: 0x0170 (R71, written 8:2EB7). 9:8940: Y to [0x1516]. Role: not traced yet. [role not traced yet]
- **1:4C56** -> t69_fn_4c56. Calls 9:89CA (routine 9:8649, task 69@8:f206). Input: 0x0170 (R71, written 8:2EB7). 9:89CA (one branch): Y to R42, the multiplier of the 9:89F6 path. Role: not traced yet. [role not traced yet]
- **1:4C76** -> t69_fn_4c76. Calls 9:89D5 (routine 9:8649, task 69@8:f206). Input: 0x0170 (R71, written 8:2EB7). 9:89D5 (other branch): Y to R42. Role: not traced yet. [role not traced yet]
- **1:4C96** -> t69_fn_4c96. Calls 9:8751 (routine 9:8649, task 69@8:f206). Input: R34 set in 9:8649 before 9:8746 (not traced). 9:8751 when [Re8+EC] differs from the mode byte: Y to [0x16A6]. Role: not traced yet. [role not traced yet]
- **1:4CB2** -> t69_fn_4cb2. Calls 9:875C (routine 9:8649, task 69@8:f206). Input: R34 as for 1:4C96. 9:875C: Y to [0x16A6]. Role: not traced yet. [role not traced yet]
- **1:4CCE** -> t69_table. Calls 9:8848,9:8ACF (routine 9:8649, task 69@8:f206). 9:8848: cell to [0x02D8]; 9:8ACF: cell into 8:5B68 with the 0x1296/0x1298 long. Rows 1-8 by spacing (rows reached: 1, since the row normaliser is flat 0). Cells read 128. Role: not traced yet. [role not traced yet]

## 5. Small tasks (12, 16, 18, 20, 23, 29, 32, 52, 54, 70, 87; and 1:3896)

1:3896 is read at 9:919D inside subroutine 9:9090, whose only static caller is 9:90B7 (scall); no background task's call tree reaches it (census).

- **1:239C** -> t54_fn_239c. Calls 8:EA3E (routine 8:E98F, task 54@8:e98f). Input: R2A set in 8:E98F (not traced). 8:EA3E (R45 bit 1 clear): low byte of Y to [0x1653] (8:EA69); its partner 1:23E0 fills [0x1654] and [0x15C2]. Role: not traced yet. [role not traced yet]
- **1:23B0** -> t54_fn_23b0. Calls 8:EA51 (routine 8:E98F, task 54@8:e98f). Input: as 1:239C. 8:EA51 (R45 bit 1 set): low byte of Y to [0x1653]. Role: not traced yet. [role not traced yet]
- **1:23C4** -> t54_tp_limit. Calls 8:EB6C,8:EB77 (routine 8:EAFD, task 54@8:e98f). Input: R28 = [0x15BE] (stored 8:EB5E); R46 = R28 + [Rf2+C]. Two calls: 8:EB6C (X = R28 + [Rf2+C]) to [0x15BC], 8:EB77 (X = R28) to [0x15BA]; both compared with TP above closed R7B, setting or clearing R44 bit 7 (8:EB82-EBA0). Role: not traced yet. [role not traced yet]
- **1:23E0** -> t54_fn_23e0. Calls 8:EA48 (routine 8:E98F, task 54@8:e98f). Input: as 1:239C. 8:EA48: Y to [0x15C2]; its low byte to [0x1654]. Role: not traced yet. [role not traced yet]
- **1:23F8** -> t54_fn_23f8. Calls 8:EA5B (routine 8:E98F, task 54@8:e98f). Input: as 1:239C. 8:EA5B: Y to [0x15C2] and [0x1654]. Role: not traced yet. [role not traced yet]
- **1:2C45** -> t52_fn_2c45. Calls 0:7443 (routine 0:732F, task 52@8:f0da). Input: 0x139D ([Re4+1D], written 0:7847). 0:7443: Y in the high byte of R3E, subtracted from [Rfa+22] and used as a limit (0:744C-746A). Role: not traced yet. [role not traced yet]
- **1:32B0** -> fn_32b0. Calls 8:3426,9:6BA1 (routine 8:33F8,9:6B05, task 6@8:33f8,29@8:f1b2). Input: 0x1239. 8:3426 (task 6) and 9:6BA1 (task 29, plus [0x06D9], clipped): Y to [0x1526] and Y x [Ree+4] (HSO time constant) to [0x02C6]. Role: not traced yet. [role not traced yet]
- **1:385E** -> ad5_transfer. Calls 8:3492 (routine 8:345A, task 20@8:345a). Input: 0x036A (A/D channel 5, table 1:7B85). 8:3492 (task 20): Y clipped to 0xFF into [0x1321] and copied to [0x1322]. 0 below 0x0A00, 255 above 0xFA00. Which sensor is on channel 5: not traced yet. [role not traced yet]
- **1:3896** -> ad12_transfer. Calls 9:919D (routine 9:9090, task none). Input: 0x0374 (A/D channel 12, table 1:7B85). 9:919D in subroutine 9:9090 (called from 9:90B7): Y x [Rfe+398] / [0x1239] (the input of 1:32B0) into [0x03DA]. No background task reaches 9:90B7 statically. Which sensor: not traced yet. [role not traced yet]
- **1:3F68** -> load_thr_rpm_r6d. Calls 0:71F2 (routine 0:7107, task 23@8:f0c8). Input: 0x0176 (R77, written 8:4C88; rpm x 4). 0:71F2 (task 23): load [0x1314] above Y, or R54 bit 0 set, sets R6D bit 7 and runs the [Rf8+2] counter (0:7204-7218); otherwise R6D bit 6 is set (0:721A). Role of R6D bits 6/7: not traced yet. [role not traced yet]
- **1:4D11** -> t70_fn_4d11. Calls 8:E463 (routine 8:E435, task 70@8:e435). Input: R46 = weighted sum formed at 8:E455-E45C, also stored to [0x1491]. 8:E463 (task 70, after the knock DTC sites 8:E3D0/E3D9): Y to [0x1492], compared with Rc8 (8:E475). Flat 0. Role: not traced yet. [role not traced yet]
- **1:52D8** -> t87_fn_52d8. Calls 8:C3EE (routine 8:C3AD, task 87@8:ca60). Input: 0x017A (R7B = R79 - R7D clamped at 0, written 8:4870). 8:C3EE (task 87): engine speed [0x1290] above Y sets bit 3 of [0x13AE]. Flat 10600 (2650 rpm). Role: not traced yet. [role not traced yet]
- **1:5516** -> t32_fn_5516. Calls 9:6CC7 (routine 9:6CB8, task 32@8:f1c4). Input: [Rd2+5F] = 0x02DF, sign-extended. 9:6CC7: Y compared with [0x173A]; above, R69 bit 5 set. Role: not traced yet. [role not traced yet]
- **1:63A8** -> t16_rpm. Calls 8:CC4E (routine 8:CB7B, task 16@8:cb7b). Input: 0x0176 (R77, written 8:4C88; rpm x 4). 8:CC4E: Y >> 1 compared with [0x171A]; Rad bit 7. Role: not traced yet. [role not traced yet]
- **1:77F0** -> t12_fn_77f0. Calls 8:3A8D (routine 8:39D2, task 12@8:39d2). Input: R2C from 8:3AC5. 8:3A8D: Y equal to [Rfe+8F] is stored to [0x06DE] and sets bit 4 of [0x03AC]. Role: not traced yet. [role not traced yet]
- **1:7800** -> t18_rpm_a. Calls 8:CC80 (routine 8:CC7C, task 18@8:cc7c). Input: 0x0176 (R77, written 8:4C88; rpm x 4). 8:CC80: Y compared with [0x171A]; R64 bit 6. Flat 0. Role: not traced yet. [role not traced yet]
- **1:7818** -> t18_rpm_b. Calls 8:CCB6 (routine 8:CC7C, task 18@8:cc7c). Input: 0x0176 (R77, written 8:4C88; rpm x 4). 8:CCB6: Y compared with [0x171A]; R6A bit 6. Flat 0. Role: not traced yet. [role not traced yet]
- **1:7858** -> t5_fn_7858. Calls 8:39B8 (routine 8:37BA, task 5@8:37ba). Input: 0x0A7E ([Rdc+FE], written 0:8DDE/8E1C/931A/9332). 8:39B8 (end of the ECT routine 8:37BA): [0x179C] above Y raises a DTC through 0:8525 (args 08 09 01). Role: not traced yet. [role not traced yet]

## 6. Task 83 (9:5CAB, 8:BAE2)

- **1:6884** -> t83_tft_a. Calls 9:5CD9 (routine 9:5CAB, task 83@8:ca08). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 9:5CD9 (byte [Re2+4C] above the gear code [0x12CB]): Y used with R46 = 10 (9:5CE2). Role: not traced yet. [role not traced yet]
- **1:68A4** -> t83_tft_b. Calls 9:5CCE (routine 9:5CAB, task 83@8:ca08). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 9:5CCE: Y to 9:5D2D. Role: not traced yet. [role not traced yet]
- **1:68D4** -> t83_ect. Calls 8:BAF4 (routine 8:BAE2, task 83@8:ca08). Input: 0x00C5 (Rc5, signed byte). 8:BAF4: X = ECT (ldsbw R44,Rc5); R46 compared with Y, with RPM windows [Rfe+4D8..4DE]. Role: not traced yet. [role not traced yet]

## 7. Task 39 (9:7225, 9:75DD)

9:75DD-75EB: "ldb R34,3; cmpb R34,[Rf6+16]; jnc 762D" skips 1:7960/7988/79B0 unless the transmission-type byte is above 3 [FACT]; RUTH has 02 (1:36F4), so they
are not read [FACT]. 9:7225 picks set 1 or set 2 by Rc3 bit 3 and stores four values to [0x06C4], [0x06C6], [0x06D2], [0x06D3] [FACT].

- **1:7870** -> t39_set1_a. Calls 9:724B (routine 9:7225, task 39@8:f1ee). Input: [Rde+8F] = 0x100F (short offset), loaded to R44 at 9:7244. 9:7225: set 1 (Rc3 bit 3 set); Y to [0x06C4]. Breakpoints 200/190, 120, 80, 57, 42 (the scout read them as per-gear N/V points, INFERENCE weak). Role: not traced yet. [role not traced yet]
- **1:7898** -> t39_set1_b. Calls 9:7257 (routine 9:7225, task 39@8:f1ee). Input: [Rde+8F] = 0x100F (short offset), loaded to R44 at 9:7244. 9:7225: set 1 (Rc3 bit 3 set); Y to [0x06C6]. Breakpoints 200/190, 120, 80, 57, 42 (the scout read them as per-gear N/V points, INFERENCE weak). Role: not traced yet. [role not traced yet]
- **1:78C0** -> t39_set1_c. Calls 9:7263 (routine 9:7225, task 39@8:f1ee). Input: [Rde+8F] = 0x100F (short offset), loaded to R44 at 9:7244. 9:7225: set 1 (Rc3 bit 3 set); Y to [0x06D2]. Breakpoints 200/190, 120, 80, 57, 42 (the scout read them as per-gear N/V points, INFERENCE weak). Role: not traced yet. [role not traced yet]
- **1:78D4** -> t39_set1_d. Calls 9:726F (routine 9:7225, task 39@8:f1ee). Input: [Rde+8F] = 0x100F (short offset), loaded to R44 at 9:7244. 9:7225: set 1 (Rc3 bit 3 set); Y to [0x06D3]. Breakpoints 200/190, 120, 80, 57, 42 (the scout read them as per-gear N/V points, INFERENCE weak). Role: not traced yet. [role not traced yet]
- **1:78E8** -> t39_set2_a. Calls 9:727D (routine 9:7225, task 39@8:f1ee). Input: [Rde+8F] = 0x100F (short offset), loaded to R44 at 9:7244. 9:7225: set 2 (Rc3 bit 3 clear); Y to [0x06C4]. Breakpoints 200/190, 120, 80, 57, 42 (the scout read them as per-gear N/V points, INFERENCE weak). Role: not traced yet. [role not traced yet]
- **1:7910** -> t39_set2_b. Calls 9:7289 (routine 9:7225, task 39@8:f1ee). Input: [Rde+8F] = 0x100F (short offset), loaded to R44 at 9:7244. 9:7225: set 2 (Rc3 bit 3 clear); Y to [0x06C6]. Breakpoints 200/190, 120, 80, 57, 42 (the scout read them as per-gear N/V points, INFERENCE weak). Role: not traced yet. [role not traced yet]
- **1:7938** -> t39_set2_c. Calls 9:7295 (routine 9:7225, task 39@8:f1ee). Input: [Rde+8F] = 0x100F (short offset), loaded to R44 at 9:7244. 9:7225: set 2 (Rc3 bit 3 clear); Y to [0x06D2]. Breakpoints 200/190, 120, 80, 57, 42 (the scout read them as per-gear N/V points, INFERENCE weak). Role: not traced yet. [role not traced yet]
- **1:794C** -> t39_set2_d. Calls 9:72A1 (routine 9:7225, task 39@8:f1ee). Input: [Rde+8F] = 0x100F (short offset), loaded to R44 at 9:7244. 9:7225: set 2 (Rc3 bit 3 clear); Y to [0x06D3]. Breakpoints 200/190, 120, 80, 57, 42 (the scout read them as per-gear N/V points, INFERENCE weak). Role: not traced yet. [role not traced yet]
- **1:7960** -> t39_fn_7960. Calls 9:7603 (routine 9:75DD, task 39@8:f1ee). Input: 0x079E (written 9:22C1). 9:7603: Y to [0x03CA]. Runs only when the transmission-type byte [Rf6+16] is above 3 (9:75E4-75EB); RUTH has 02, so it is not read. Role: not traced yet. [role not traced yet]
- **1:7988** -> t39_fn_7988. Calls 9:7620 (routine 9:75DD, task 39@8:f1ee). Input: 0x03C6 ([Rd4+46] = R77 copied at 9:75FF; rpm x 4). 9:7620: Y to [0x06CA]. Same gate as 1:7960 (not read in RUTH). Role: not traced yet. [role not traced yet]
- **1:79B0** -> t39_fn_79b0. Calls 9:7613 (routine 9:75DD, task 39@8:f1ee). Input: 0x03C6, as 1:7988. 9:7613: Y to [0x06CC]. Same gate as 1:7960 (not read in RUTH). Role: not traced yet. [role not traced yet]

## 8. Task 81 (8:914E): the transmission block

Task 81 calls 21 routines (8:914E-919F): 8:B99D, 8:48A0, 9:5FDD, 9:60D9, 9:6344, 8:4189, 0:AD80, 8:9634, 8:94DF, 8:9A52, 8:9516, 8:9EA0, 0:B279, 8:9F17,
8:9F51, 0:A18A, 8:A499, 8:ADE2, 0:A8D4, 0:A92F, 8:B97E, 8:BAA1 [FACT]. INFERENCE that it is automatic-transmission control: it reads the TFT sensor (0x12B0),
a turbine speed and the speed ratio, a torque-ratio-shaped curve (1:5CB0), gear-indexed function sets, 3-bit solenoid-pattern tables (1:2102/1:2132) and a
range-selector code; DTC sites of that kind (P0731-P0734, P0741, P0750/P0755, P1746/P1747) are in the image (rom-scout section 4). The rom-scout verdict for the
car is a manual gearbox (INFERENCE); the code is present and runs, but its effect on a manual car was not traced. No entry here is named for a role the trace
did not reach: most are "Transmission block: <input> to <output>", with "Role: not traced yet" in the note.


## 9. Shift-solenoid tables (8:9F51)

- **1:2102** -> sol_pattern_a. Calls 8:A07E (routine 8:9F51, task 81@8:914e). 8:A07E (task 81 via 8:9F51), chosen by R56 bit 4 set (8:A069): column = gear code [0x12CB] / 2 (shlb R34,3 into 4.4), row = byte [Rd6+7D] / 2 (shlb R36,3); cell bits 0-2 go to [Re2+7C] logic and on to [Re2+51]/[Re2+1C] (8:A081-A0AC). Cells are 3-bit patterns, nonzero only in columns 1-4 (gears 1-4). INFERENCE: [Rd6+7D] is the range-selector code and the cell is the shift-solenoid pattern (the scout read these as gear-to-solenoid tables). [traced]
- **1:2132** -> sol_pattern_b. Calls 8:A07E (routine 8:9F51, task 81@8:914e). 8:A07E (task 81 via 8:9F51), chosen by R56 bit 4 clear (8:A069): column = gear code [0x12CB] / 2 (shlb R34,3 into 4.4), row = byte [Rd6+7D] / 2 (shlb R36,3); cell bits 0-2 go to [Re2+7C] logic and on to [Re2+51]/[Re2+1C] (8:A081-A0AC). Cells are 3-bit patterns, nonzero only in columns 1-4 (gears 1-4). INFERENCE: [Rd6+7D] is the range-selector code and the cell is the shift-solenoid pattern (the scout read these as gear-to-solenoid tables). [traced]

## 10. Torque ratio (8:943F, 8:AA15, 8:ACEA)

- **1:5CB0** -> tc_torque_ratio. Calls 8:9479,8:AA1E,8:AD4D (routine 8:943F,8:AA15,8:ACEA, task 81@8:914e). Input: 0x12AC ([Re2+2C] = turbine x 16384 / engine, written 8:93F2). Three calls: 8:9479 (Y to R44, then x R32), 8:AA1E, 8:AD4D (x R34). X = turbine / engine speed x 16384 (8:93E5-93F2). Y = 1.0 from speed ratio 0.84 up and 2.15 at stall: the shape of a converter torque-ratio curve (INFERENCE). [traced]

## 11. 0:A18A

0:A18A sets the mode byte [Re6+5A] (0-3) from [Re6+58] bits and R87 bit 7 (0:A18B-A1EC), then at a shift event (R87 bit 2) captures [0x1290] into [0x1288]
and looks up 1:7788 (modes 0/1) or 1:77A0 (modes 2/3) [FACT].

- **1:7788** -> t_7788. Calls 0:A250 (routine 0:A18A, task 81@8:914e). 0:A250 (2814, 4 columns, 8.8) for mode byte [Re6+5A] 0 or 1, offset [Rfe+1FC]: cell x 32 to word [0x16F6] and + the offset to [0x16F8] (0:A255-A267). Role: not traced yet. [role not traced yet]
- **1:77A0** -> t_77a0. Calls 0:A250 (routine 0:A18A, task 81@8:914e). 0:A250 (2814, 4 columns, 8.8) for mode byte [Re6+5A] 2 or 3, offset [Rfe+1FE]: cell x 32 to word [0x16F6] and + the offset to [0x16F8] (0:A255-A267). Role: not traced yet. [role not traced yet]
- **1:77B8** -> t81_nsp_col. Calls 0:A204 (routine 0:A18A, task 81@8:914e). Input: 0x1290 ([Re2+10], written 8:9204: 90,000,000 / (filtered PIP period 0x13D8 x cylinders), filtered). 0:A204 (when R87 bit 2): Y = 8.8 column. Normaliser of axis ax2_77b8. [traced]
- **1:77D4** -> t81_tft_row. Calls 0:A210 (routine 0:A18A, task 81@8:914e). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 0:A210: Y = 8.8 row. Normaliser of axis ax2_77d4. [traced]

## 12. 0:A2D1 (called from 8:A4CA)

0:A2D1 returns a byte in R3E/R3C to 8:A4CF; its branches use the mode byte [Re6+5A]: modes 2-3 read 1:5D38, 1:5DA8, 1:5E18; modes 0-1 read 1:5EF0,
1:5F0C, 1:5F28; the array index R24 = 0, 1, 2 for the three 0x1C-stride sets [FACT].

- **1:5C90** -> f_5c90. Calls 0:A4F3 (routine 0:A2D1, task 81@8:914e). Input: 0x017B (high byte of R7B). 0:A4F3: R3E is capped at Y (0:A4FC-A501). Role: not traced yet. [role not traced yet]
- **1:5CA0** -> f_5ca0. Calls 0:A4E8,8:AA01 (routine 0:A2D1,8:AA00, task 81@8:914e). Input: 0x017B (high byte of R7B). 0:A4E8 (R2A bit 6) and 8:AA01 (routine 8:AA00, R3C then replaced by [Rfc+117] in one branch): R3E capped at Y. Role: not traced yet. [role not traced yet]
- **1:5D38** -> f_5d38. Calls 0:A35B (routine 0:A2D1, task 81@8:914e). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 0:A35B: Y low byte to R3E, the byte result of 0:A2D1 (mode [Re6+5A] 2 or 3). Role: not traced yet. [role not traced yet]
- **1:5D54** -> f_5d54, f_5d70, f_5d8c. Calls 0:A45E (routine 0:A2D1, task 81@8:914e). Input: 0x1288 ([Re2+8], copy of 0x1290 taken at 0:A1F7). 0:A45E/A476/A48D: register-entry 2724 at Rfc + base + 0x1C x R24; R24 = 0, 1 or 2 from the mode byte [Re6+5A] (0:A41A-A42D: mode 0 or 3 -> 0, 2 -> 1, 1 -> 2); X = [0x1288] (0:A489). Role: not traced yet. [role not traced yet]
- **1:5DA8** -> f_5da8. Calls 0:A393 (routine 0:A2D1, task 81@8:914e). Input: 0x1290 ([Re2+10], written 8:9204: 90,000,000 / (filtered PIP period 0x13D8 x cylinders), filtered). 0:A393: Y to R42, then 1:5E18 to R3C; the difference is used with [Rea+78] (0:A492-A4A4). Role: not traced yet. [role not traced yet]
- **1:5DC4** -> f_5dc4, f_5de0, f_5dfc. Calls 0:A476 (routine 0:A2D1, task 81@8:914e). Input: 0x1288 ([Re2+8], copy of 0x1290 taken at 0:A1F7). 0:A45E/A476/A48D: register-entry 2724 at Rfc + base + 0x1C x R24; R24 = 0, 1 or 2 from the mode byte [Re6+5A] (0:A41A-A42D: mode 0 or 3 -> 0, 2 -> 1, 1 -> 2); X = [0x1288] (0:A489). Role: not traced yet. [role not traced yet]
- **1:5E18** -> f_5e18. Calls 0:A39F (routine 0:A2D1, task 81@8:914e). Input: 0x1290 ([Re2+10], written 8:9204: 90,000,000 / (filtered PIP period 0x13D8 x cylinders), filtered). 0:A39F: Y to R3C, compared with 1:5DA8 (0:A492). Role: not traced yet. [role not traced yet]
- **1:5E34** -> f_5e34, f_5e50, f_5e6c. Calls 0:A48D (routine 0:A2D1, task 81@8:914e). Input: 0x1288 ([Re2+8], copy of 0x1290 taken at 0:A1F7). 0:A45E/A476/A48D: register-entry 2724 at Rfc + base + 0x1C x R24; R24 = 0, 1 or 2 from the mode byte [Re6+5A] (0:A41A-A42D: mode 0 or 3 -> 0, 2 -> 1, 1 -> 2); X = [0x1288] (0:A489). Role: not traced yet. [role not traced yet]
- **1:5EF0** -> f_5ef0. Calls 0:A366 (routine 0:A2D1, task 81@8:914e). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 0:A366: as 1:5D38 for mode 0 or 1. Role: not traced yet. [role not traced yet]
- **1:5F0C** -> f_5f0c. Calls 0:A3AF (routine 0:A2D1, task 81@8:914e). Input: 0x1290 ([Re2+10], written 8:9204: 90,000,000 / (filtered PIP period 0x13D8 x cylinders), filtered). 0:A3AF: as 1:5DA8 for mode 0 or 1. Role: not traced yet. [role not traced yet]
- **1:5F28** -> f_5f28. Calls 0:A3BB (routine 0:A2D1, task 81@8:914e). Input: 0x1290 ([Re2+10], written 8:9204: 90,000,000 / (filtered PIP period 0x13D8 x cylinders), filtered). 0:A3BB: as 1:5E18 for mode 0 or 1. Role: not traced yet. [role not traced yet]

## 13. 0:A63C

- **1:5E88** -> f_5e88. Calls 0:A667 (routine 0:A63C, task 81@8:914e). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 0:A667 (2713: X and Y signed): Y + byte [Re2+59], clipped 0-255 (0:A670-A682). Role: not traced yet. [role not traced yet]

## 14. Shift-event routines 0:A92F, 0:A9D1, 0:AA4C, 0:AAE5, 0:AB4D

0:A92F (task 81): when the gear code [0x12CB] differs from [Re2+50] and TP high byte exceeds [Rfc+8]: upshift (higher code) -> 0:AA4C; downshift -> 0:AB4D
and 0:AAE5 (0:A942-A970) [FACT]. Census addresses 1:535E and 1:53FE are the gear-code-0 bases of their arrays; the first member read (gear code 2) is 1:537E and
1:540E [FACT, from the index arithmetic at 0:ABA6-ABB3 and 0:AB4D-AB5A].

- **1:2A20** -> t_2a20. Calls 0:AA7E (routine 0:AA4C, task 81@8:914e). 0:AA7E (2802, 8 columns, 4.4), gear code 4 only: cell to [0x12EF] (0:AABA) with byte [Rfc+9] in R30. Role: not traced yet. [role not traced yet]
- **1:2A60** -> t_2a60, t_2a84, t_2aa8. Calls 0:AB32 (routine 0:AAE5, task 81@8:914e). 0:AB32 (2802, 6 columns, 4.4) at Rf4+498 + 0x24 x (([0x12CB]-2)>>1): cell to [0x12EF]; [Rfc+C+index] to [0x12EE]. 6 rows by the 0x24 stride. Role: not traced yet. [role not traced yet]
- **1:52FE** -> t81_tp_col_2a20. Calls 0:AA5E (routine 0:AA4C, task 81@8:914e). Input: 0x017B (high byte of R7B). 0:AA5E: Y to R34, the 4.4 column of 1:2A20. [traced]
- **1:530E** -> t81_102d_row_2a20. Calls 0:AA6A (routine 0:AA4C, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 0:AA6A: Y to R36, the 4.4 row of 1:2A20. [traced]
- **1:531E** -> f_531e, f_532e, f_533e. Calls 0:AB01 (routine 0:AAE5, task 81@8:914e). Input: 0x017B (high byte of R7B). 0:AB01: 26C1 at Rfc+3C8 + 0x10 x (([0x12CB]-2)>>1), X = byte 0x017B; Y to R34, the 4.4 column of the 1:2A60 table set. Reached on a downshift (0:A953-A970: gear code below [Re2+50]), so gear codes 2-6 only (INFERENCE). Role: not traced yet. [role not traced yet]
- **1:534E** -> f_534e, f_535e, f_536e. Calls 0:AB1A (routine 0:AAE5, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 0:AB1A: 26C1 at Rfc+3F8 + 0x10 x (([0x12CB]-2)>>1); Y to R36, the 4.4 row of the 1:2A60 table set. Role: not traced yet. [role not traced yet]
- **1:535E** -> f_537e, f_539e, f_53be. Calls 0:ABBB (routine 0:AB4D, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 0:ABBB: 2724 at Rfc+428 + 0x10 x [0x12CB] - 0x20 (so gear code 2 reads 1:537E, not the census address 1:535E, which is the gear-code-0 base); X = byte 0x102D; Y to [0x1030]. Downshift path, gear codes 2-6. Role: not traced yet. [role not traced yet]
- **1:53FE** -> f_540e, f_541e, f_542e. Calls 0:AB62 (routine 0:AB4D, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 0:AB62: 26C1 at Rfc+4B8 + 8 x [0x12CB] - 0x10 (gear code 2 reads 1:540E; the census address 1:53FE is the gear-code-0 base); Y blends the words [Rfc+E0+code] and [Rfc+E2+code] (x Y >> 7) into [0x1046] (0:AB67-ABA2). Role: not traced yet. [role not traced yet]
- **1:543E** -> f_543e. Calls 0:AA9E (routine 0:AA4C, task 81@8:914e). Input: 0x017B (high byte of R7B). 0:AA9E (gear code 6): Y to [0x12EF], with [Rfc+A]. Role: not traced yet. [role not traced yet]
- **1:544E** -> f_544e. Calls 0:AAAD (routine 0:AA4C, task 81@8:914e). Input: 0x017B (high byte of R7B). 0:AAAD (other gear codes): Y to [0x12EF], with [Rfc+B]. Role: not traced yet. [role not traced yet]
- **1:548E** -> f_548e. Calls 0:AA3E (routine 0:A9D1, task 81@8:914e). Input: R42 = R24 x [Re2+1C] long product, high word (0:AA1E-AA21). 0:AA3E (gear code not 6 or 8): Y to [0x104C]. Role: not traced yet. [role not traced yet]
- **1:54AA** -> f_54aa. Calls 0:AA33 (routine 0:A9D1, task 81@8:914e). Input: as 1:548E. 0:AA33 (gear code 6 or 8): Y to [0x104C]. Role: not traced yet. [role not traced yet]
- **1:54C6** -> f_54c6. Calls 0:AA8C (routine 0:AA4C, task 81@8:914e). Input: 0x1294 ([Re2+14], written 8:92FD from the 0x0C2C counter word 0x1200 and [Rfc+41] = 4 pulses). 0:AA8C (gear code not 4): Y to [0x104E]. Role: not traced yet. [role not traced yet]
- **1:54E2** -> f_54e2. Calls 0:AA51 (routine 0:AA4C, task 81@8:914e). Input: 0x1294 ([Re2+14], written 8:92FD from the 0x0C2C counter word 0x1200 and [Rfc+41] = 4 pulses). 0:AA51 (gear code 4): Y to [0x104E]. Role: not traced yet. [role not traced yet]

## 15. 0:AD80, 0:B163, 0:B320, 8:B97E

- **1:54FE** -> f_54fe. Calls 0:AF1D (routine 0:AD80, task 81@8:914e). Input: 0x1280 ([Re2], written 8:C8B2: sum of 8 samples of 0x12B0 / 8). 0:AF1D (2713, X and Y signed): Y above TFT, and ECT not below [Rfc+5], sets R91 bit 6. Role: not traced yet. [role not traced yet]
- **1:552E** -> f_552e. Calls 0:AEED (routine 0:AD80, task 81@8:914e). Input: 0x1280 ([Re2], written 8:C8B2: sum of 8 samples of 0x12B0 / 8). 0:AEED (2713, X and Y signed), once 8 start samples are taken ([Re6+54] >= 8): TFT [0x12B0] at or above Y sets R63 bit 0; else [Rfc+40] to [Re2+49] when timer [0x17A4] is below [Rfc+44]. Role: not traced yet. [role not traced yet]
- **1:560E** -> f_560e. Calls 0:B320 (routine 0:B320, task 81@8:914e). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 0:B320: Y x R46, high byte compared with 0x40 (0:B329-B32C). Role: not traced yet. [role not traced yet]
- **1:587E** -> f_587e, f_589e, f_58be, f_58de. Calls 0:B177 (routine 0:B163, task 81@8:914e). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 0:B177 via 0:B163 (2724, R6E bit 5: X signed), called twice from 0:B258/0:B265 with R24 = 0 then 1, or 2 then 3 (R24 = 2 when [Re2+E6] >= [Rfc+246]); first Y x R2A << 10 plus the second Y to [0x1270] (0:B25A-B273). Role: not traced yet. [role not traced yet]
- **1:5C3C** -> f_5c3c. Calls 8:B981 (routine 8:B97E, task 81@8:914e). Input: 0x1280 ([Re2], written 8:C8B2: sum of 8 samples of 0x12B0 / 8). 8:B981 (2713): Y compared with TFT [0x12B0]. Role: not traced yet. [role not traced yet]

## 16. 8:4189

- **1:5546** -> t81_row_55aa. Calls 8:41DA (routine 8:4189, task 81@8:914e). Input: R42 set in 8:4189 (not traced). 8:41DA: Y byte to R36, the 4.4 row of 1:55AA. [traced]
- **1:5572** -> t81_col_55aa. Calls 8:41D0 (routine 8:4189, task 81@8:914e). Input: R34 set in 8:4189 (not traced). 8:41D0: Y byte to R34, the 4.4 column of 1:55AA. [traced]
- **1:559E** -> f_559e. Calls 8:4297 (routine 8:4189, task 81@8:914e). Input: 0x1055 ([Rde+D5], written 8:4177/8:4293). 8:4297 (26B5: Y signed): Y to [0x1054]. Role: not traced yet. [role not traced yet]
- **1:55AA** -> t_55aa. Calls 8:41EC (routine 8:4189, task 81@8:914e). 8:41EC (2802, 10 columns, 4.4): cell to [0x1059], tested for zero (8:41EF-41F6). Role: not traced yet. [role not traced yet]

## 17. 8:9516, 8:9634, 8:9C1A, 8:9CEB

8:9CEB: R26 = [Re2+4F] >> 1 (target gear code from the shift list at [Rd6+78], 8:9E43-9E52); the 0x20-stride arrays use R26 - 2 [FACT].

- **1:53DE** -> f_53de. Calls 8:969A (routine 8:9634, task 81@8:914e). Input: R34 = [Rde+AD] = 0x102D zero-extended (8:9696). 8:969A (gear code 8, R85 bit 1): Y to R24 in place of [Rfc+B4]. Role: not traced yet. [role not traced yet]
- **1:53F6** -> f_53f6. Calls 8:9CBC (routine 8:9C1A, task 81@8:914e). Input: R2A set in 8:9C1A (not traced). 8:9CBC: Y to [0x1706] (a shift timer, cleared at 8:9C56). Role: not traced yet. [role not traced yet]
- **1:5626** -> f_5626, f_5646, f_5666. Calls 8:9D9E (routine 8:9CEB, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:9D9E: 2724 at Rfc+6D0 + 0x20 x ([Re2+4F]/2 - 2), so target gear codes 4, 6, 8; Y +/- R2C compared with engine speed [0x1290] (8:9DA4-9DB4). Role: not traced yet. [role not traced yet]
- **1:5686** -> f_5686. Calls 8:9D59 (routine 8:9CEB, task 81@8:914e). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 8:9D59 (270D, X signed): Y + byte [Rfc+6C+n] then x 64 + [Rd2+E6] into R2C (8:9D60-9D6C). Role: not traced yet. [role not traced yet]
- **1:60E2** -> f_60e2, f_6102, f_6122. Calls 8:9E25 (routine 8:9CEB, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:9E25: 2724 at Rfc+118C + 0x20 x ([Re2+4F]/2 - 2); Y to R30, stored to [0x1708] (8:9E5E). Role: not traced yet. [role not traced yet]
- **1:6142** -> f_6142. Calls 8:9DE2 (routine 8:9CEB, task 81@8:914e). Input: R46 = [Rde+AD] zero-extended (8:9DCB). 8:9DE2: Y to R30 then [0x1708]. Role: not traced yet. [role not traced yet]
- **1:6162** -> f_6162. Calls 8:9DF6 (routine 8:9CEB, task 81@8:914e). Input: as 1:6142. 8:9DF6: Y to R30 then [0x1708]. Role: not traced yet. [role not traced yet]
- **1:7150** -> f_7150. Calls 8:951F (routine 8:9516, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:9516 (four lookups of byte 0x102D, results R26-R29 at 8:951F-953D). Role: not traced yet. [role not traced yet]
- **1:715C** -> f_715c. Calls 8:953D (routine 8:9516, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:9516 (four lookups of byte 0x102D, results R26-R29 at 8:951F-953D). Role: not traced yet. [role not traced yet]
- **1:7168** -> f_7168. Calls 8:9529 (routine 8:9516, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:9516 (four lookups of byte 0x102D, results R26-R29 at 8:951F-953D). Role: not traced yet. [role not traced yet]
- **1:7174** -> f_7174. Calls 8:9533 (routine 8:9516, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:9516 (four lookups of byte 0x102D, results R26-R29 at 8:951F-953D). Role: not traced yet. [role not traced yet]

## 18. 8:A1FE

- **1:5F7F** -> t81_tp_row_a1fe. Calls 8:A37E (routine 8:A1FE, task 81@8:914e). Input: 0x017B (high byte of R7B). 8:A37E: Y byte to R36 and R33, the 4.4 row of the four tables. [traced]
- **1:5F8F** -> t81_102d_col_a1fe. Calls 8:A371 (routine 8:A1FE, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:A371: Y byte to R34 and R32, the 4.4 column of the four tables. [traced]
- **1:5FA1** -> f_5fa1. Calls 8:A2A5 (routine 8:A1FE, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:A2A5: Y to [0x12D8], compared with R2C. Role: not traced yet. [role not traced yet]
- **1:5FB1** -> f_5fb1. Calls 8:A304 (routine 8:A1FE, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:A304: Y to [0x12D8], compared with R2C. Role: not traced yet. [role not traced yet]
- **1:5FC1** -> t_5fc1. Calls 8:A3AF (routine 8:A1FE, task 81@8:914e). 8:A3AF (2802, 8 columns, 4.4; column from 1:5F8F, row from 1:5F7F): cell to R2F/R2A. Role: not traced yet. [role not traced yet]
- **1:6001** -> t_6001. Calls 8:A3EC (routine 8:A1FE, task 81@8:914e). 8:A3EC (2802, 8 columns, 4.4; column from 1:5F8F, row from 1:5F7F): cell to R2A/R2F. Role: not traced yet. [role not traced yet]
- **1:6041** -> t_6041. Calls 8:A393 (routine 8:A1FE, task 81@8:914e). 8:A393 (2802, 8 columns, 4.4; column from 1:5F8F, row from 1:5F7F): cell to R2A/R2E. Role: not traced yet. [role not traced yet]
- **1:6081** -> t_6081. Calls 8:A3D0 (routine 8:A1FE, task 81@8:914e). 8:A3D0 (2802, 8 columns, 4.4; column from 1:5F8F, row from 1:5F7F): cell to R2A/R2E. Role: not traced yet. [role not traced yet]
- **1:60C1** -> f_60c1. Calls 8:A2BD (routine 8:A1FE, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:A2BD: Y to [0x12D7]. Role: not traced yet. [role not traced yet]
- **1:60D1** -> f_60d1. Calls 8:A31C (routine 8:A1FE, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:A31C: Y to [0x12D7]. Role: not traced yet. [role not traced yet]

## 19. 8:A499

Offset list 1:7C54 = 0B4C 0BAC 0B7C 0C0C 0BDC (+ Rfc = 1:5AA2, 1:5B02, 1:5AD2, 1:5B62, 1:5B32) [FACT].

- **1:5AA2** -> f_5aa2, f_5b02, f_5ad2, f_5b62, f_5b32. Calls 8:A569 (routine 8:A499, task 81@8:914e). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 8:A569: 2724 (R6E bit 5: X signed) at Rfc + word at 1:7C54 + 2k, k = 0-4 chosen by bits 1-3 of the target gear code [Re2+4F] and R82 bit 5 (8:A531-A55E); Y x R24 << 1, high byte (+R47) is the result byte (8:A56C-A57C). Role: not traced yet. [role not traced yet]
- **1:5B92** -> f_5b92. Calls 8:A54B (routine 8:A499, task 81@8:914e). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 8:A54B (2713, X and Y signed, R82 bit 5): Y to R47, added after the 1:5AA2 product (8:A574). Role: not traced yet. [role not traced yet]

## 20. 0:A11B (from 8:A4DB)

- **1:5C54** -> f_5c54, f_5c68, f_5c7c. Calls 0:A13D (routine 0:A11B, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 0:A13D: 26C1 at Rfc+CFE + 10 x min([0x12CB]-2, 4) (0:A11C-A136), X = byte 0x102D; with gear code 2 the result is ramped by [Rfc+16C]/[Rfc+16B] (0:A142-A185). Gear codes are even, so offsets 0, 20 and 40 are read. Role: not traced yet. [role not traced yet]

## 21. 8:ABCC

- **1:4AF4** -> f_4af4. Calls 8:AC48 (routine 8:ABCC, task 81@8:914e). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 8:AC48 (2713, X and Y signed; X = [0x12B0]): Y added to R24 (8:AC4F). Role: not traced yet. [role not traced yet]
- **1:5CE0** -> f_5ce0. Calls 8:AC3E (routine 8:ABCC, task 81@8:914e). Input: R28 = product formed at 8:AC31. 8:AC3E: Y zero-extended to R24, then + 1:4AF4. Role: not traced yet. [role not traced yet]
- **1:5CF8** -> f_5cf8. Calls 8:AC26 (routine 8:ABCC, task 81@8:914e). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 8:AC26 (270D, X signed): Y x R29 (ml3b, 8:AC31). Role: not traced yet. [role not traced yet]

## 22. 8:AEA2: per-gear functions of TP through 8:AF6B

8:AEA2: R26 = [0x12CB] - 4 (skipped when negative), R24 = 10 x R26; the members are 20 bytes apart (gear codes 4, 6, 8), each a byte function padded to 10 pairs
by repeating its last pair [FACT, bytes]. 8:AF6B reads R36 (base), and unless R80 bit 2, two Y-signed adders R40 (x [0x1054]) and R42 (x [Re2+5A]); the first test compares
speed ratio [0x12AC] with a threshold at Rfc+1DC (8:AEC7-AEDF) [FACT].

- **1:5806** -> f_5806, f_581a, f_582e. Calls 8:AF2B (routine 8:AEA2, task 81@8:914e). Input: 0x017B (high byte of R7B). 8:AEA2 via 8:AF6B: 26C1 with X = byte 0x017B; R24 = 10 x ([0x12CB] - 4), so gear codes 4, 6, 8 read offsets 0, 20, 40 (20 bytes, 10 byte pairs, each). Adder x byte [Re2+5A], Y signed. The tests set or clear R62 bit 3 (8:AF2F-AF34). Role: not traced yet. [role not traced yet]
- **1:5842** -> f_5842, f_5856, f_586a. Calls 8:AF04 (routine 8:AEA2, task 81@8:914e). Input: 0x017B (high byte of R7B). 8:AEA2 via 8:AF6B: 26C1 with X = byte 0x017B; R24 = 10 x ([0x12CB] - 4), so gear codes 4, 6, 8 read offsets 0, 20, 40 (20 bytes, 10 byte pairs, each). Adder: Y signed (R6E bit 4, 8:AF9B), x byte [Re2+5A] (8:AFAA). The tests set or clear R62 bit 3 (8:AF2F-AF34). Role: not traced yet. [role not traced yet]
- **1:58FE** -> f_58fe, f_5912, f_5926. Calls 8:AF04 (routine 8:AEA2, task 81@8:914e). Input: 0x017B (high byte of R7B). 8:AEA2 via 8:AF6B: 26C1 with X = byte 0x017B; R24 = 10 x ([0x12CB] - 4), so gear codes 4, 6, 8 read offsets 0, 20, 40 (20 bytes, 10 byte pairs, each). Base value of the first test (8:AF04, R36); the result is compared with speed ratio [0x12AC] after the two adders. The tests set or clear R62 bit 3 (8:AF2F-AF34). Role: not traced yet. [role not traced yet]
- **1:593A** -> f_593a, f_594e, f_5962. Calls 8:AF04 (routine 8:AEA2, task 81@8:914e). Input: 0x017B (high byte of R7B). 8:AEA2 via 8:AF6B: 26C1 with X = byte 0x017B; R24 = 10 x ([0x12CB] - 4), so gear codes 4, 6, 8 read offsets 0, 20, 40 (20 bytes, 10 byte pairs, each). Replaces 1:58FE when R80 bit 2 is set (8:AEFB); no adders then. The tests set or clear R62 bit 3 (8:AF2F-AF34). Role: not traced yet. [role not traced yet]
- **1:5976** -> f_5976, f_598a, f_599e. Calls 8:AF04 (routine 8:AEA2, task 81@8:914e). Input: 0x017B (high byte of R7B). 8:AEA2 via 8:AF6B: 26C1 with X = byte 0x017B; R24 = 10 x ([0x12CB] - 4), so gear codes 4, 6, 8 read offsets 0, 20, 40 (20 bytes, 10 byte pairs, each). Adder: Y x byte [0x1054] (sml2b, 8:AF8B), R6E bit 4 set: Y signed (8:AF85). The tests set or clear R62 bit 3 (8:AF2F-AF34). Role: not traced yet. [role not traced yet]
- **1:59B2** -> f_59b2, f_59c6, f_59da. Calls 8:AF2B (routine 8:AEA2, task 81@8:914e). Input: 0x017B (high byte of R7B). 8:AEA2 via 8:AF6B: 26C1 with X = byte 0x017B; R24 = 10 x ([0x12CB] - 4), so gear codes 4, 6, 8 read offsets 0, 20, 40 (20 bytes, 10 byte pairs, each). Base value of the second test (8:AF2B). The tests set or clear R62 bit 3 (8:AF2F-AF34). Role: not traced yet. [role not traced yet]
- **1:59EE** -> f_59ee, f_5a02, f_5a16. Calls 8:AF2B (routine 8:AEA2, task 81@8:914e). Input: 0x017B (high byte of R7B). 8:AEA2 via 8:AF6B: 26C1 with X = byte 0x017B; R24 = 10 x ([0x12CB] - 4), so gear codes 4, 6, 8 read offsets 0, 20, 40 (20 bytes, 10 byte pairs, each). Replaces 1:59B2 when R80 bit 2 is set (8:AF22). The tests set or clear R62 bit 3 (8:AF2F-AF34). Role: not traced yet. [role not traced yet]
- **1:5A2A** -> f_5a2a, f_5a3e, f_5a52. Calls 8:AF2B (routine 8:AEA2, task 81@8:914e). Input: 0x017B (high byte of R7B). 8:AEA2 via 8:AF6B: 26C1 with X = byte 0x017B; R24 = 10 x ([0x12CB] - 4), so gear codes 4, 6, 8 read offsets 0, 20, 40 (20 bytes, 10 byte pairs, each). Adder x byte [0x1054], Y signed. The tests set or clear R62 bit 3 (8:AF2F-AF34). Role: not traced yet. [role not traced yet]

## 23. 8:A63F: signed byte 0x12E3

Offset lists (+ Rfe = 0x63F4): 1:7C5E -> 1:74D6 74EC 7502 7518 752E 7544 755A; 1:7C6C -> 1:743C 7452 7468 747E 7494 74AA 74C0; 1:7C7A -> 1:7180 71E4 7248
72AC 7310 7374 73D8 [FACT]. R26 = 0-12 even from R2A/R82/R80/R71 bits (8:A72B-A76E). R44 = table + adders, clipped to 0x7F/0x80 and stored to [0x12E3] at 8:A9F1 [FACT].

- **1:5A96** -> f_5a96. Calls 8:A640 (routine 8:A63F, task 81@8:914e). Input: 0x1055 ([Rde+D5]). 8:A640: Y to [0x105C], later halved as the weight of the 1:5F44/1:6182 adders (8:A894). Role: not traced yet. [role not traced yet]
- **1:5F44** -> f_5f44, f_5f56, f_5f68. Calls 8:A88E,8:A8B1 (routine 8:A63F, task 81@8:914e). Input: 0x017B (high byte of R7B). 8:A88E: 26C1 at Rfc+FEE/1000/1012 chosen by R2A, R82, R80 and R71 bits (8:A835-A881), Y signed; Y x ([0x105C]/2) >> 6 added to R44. Role: not traced yet. [role not traced yet]
- **1:6182** -> f_6182, f_6194, f_61a6, f_61b8, f_61ca, f_61dc, f_61ee. Calls 8:A88E,8:A8B1 (routine 8:A63F, task 81@8:914e). Input: 0x017B (high byte of R7B). 8:A88E/8:A8B1: 26C1 at Rfc+122C-1298 (stride 0x12) chosen by the same bits; at 8:A8B1 Y (signed) x byte [Re2+5A], high byte added to R44. Role: not traced yet. [role not traced yet]
- **1:7180** -> t_7180, t_71e4, t_7248, t_72ac, t_7310, t_7374, t_73d8. Calls 8:A7A6 (routine 8:A63F, task 81@8:914e). 8:A7A6: 27FD (signed, 10 columns, 4.4) at Rfe + word at 1:7C7A + R26; cell + R32 to R44, the signed byte stored to [0x12E3] at 8:A9F1 after the adders. Role: not traced yet. [role not traced yet]
- **1:743C** -> f_743c, f_7452, f_7468, f_747e, f_7494, f_74aa, f_74c0. Calls 8:A793 (routine 8:A63F, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:A793: 26C1 at Rfe + word at 1:7C6C + R26; Y to R36, the 4.4 row. Role: not traced yet. [role not traced yet]
- **1:74D6** -> f_74d6, f_74ec, f_7502, f_7518, f_752e, f_7544, f_755a. Calls 8:A780 (routine 8:A63F, task 81@8:914e). Input: 0x017B (high byte of R7B). 8:A780: 26C1 at Rfe + word at 1:7C5E + R26, R26 = 0-12 (even) from the mode bits of R2A, R82, R80, R71 (8:A72B-A76E); Y to R34, the 4.4 column. Role: not traced yet. [role not traced yet]
- **1:7570** -> f_7570, f_7588, f_75a0, f_75b8, f_75d0, f_75e8, f_7600. Calls 8:A695,8:A7C6 (routine 8:A63F, task 81@8:914e). Input: 0x12B0 ([Re2+30], written 8:C8E6: filtered 0x14D0 = fn 1:20C6 of A/D channel 0). 8:A695 (R26 = 12 x R30, R30 = 0, 4 or 10) and 8:A7C6 (R26 = 12 x mode index): 2724 at Rfe+117C, R6E bit 5 (X signed); Y to R2C, the multiplier of the 1:7638 term (8:A7DE) or of [Rfc+17E+n]. Role: not traced yet. [role not traced yet]
- **1:7618** -> f_7618. Calls 8:A910 (routine 8:A63F, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:A910 (26C1 at Rfe+1224, Y signed), when R2A bit 3 and [Re2+50] = 2 (8:A8D2-A8E5): Y added to R44. Role: not traced yet. [role not traced yet]
- **1:7628** -> f_7628. Calls 8:A910 (routine 8:A63F, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:A910 (26C1 at Rfe+1234, Y signed), when R2A bit 4 and [Re2+50] = 4: Y added to R44. Role: not traced yet. [role not traced yet]
- **1:7638** -> f_7638, f_7650, f_7668, f_7680, f_7698, f_76b0, f_76c8. Calls 8:A7DB (routine 8:A63F, task 81@8:914e). Input: 0x017A (R7B = R79 - R7D clamped at 0, written 8:4870). 8:A7DB: 2724 at Rfe+1244 + 12 x R26; Y x R2C >> 7 to [0x1050]. Role: not traced yet. [role not traced yet]
- **1:76E0** -> f_76e0, f_76f0, f_7700. Calls 8:A6FD (routine 8:A63F, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:A6FD (shift path): 26C1 at Rfe+12EC + 16 x (([Re2+4F]-2)>>1), Y signed; Y to R44. Same path as 1:7764: target gear code 8 never reaches it (8:A66B), so 3 members (FACT). Role: not traced yet. [role not traced yet]
- **1:7710** -> f_7710, f_771c, f_7728, f_7734, f_7740, f_774c, f_7758. Calls 8:A824 (routine 8:A63F, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:A824: 26C1 at Rfe+131C + 12 x (R26/2), R6E bit 4 (Y signed); Y to [0x12E5]. Role: not traced yet. [role not traced yet]
- **1:7764** -> f_7764, f_7770, f_777c. Calls 8:A6E3 (routine 8:A63F, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 8:A6E3 (shift path): 26C1 at Rfe+1370 + 12 x (([Re2+4F]-2)>>1), Y signed; Y to [0x12E5]. The path is skipped for target gear code 8: 8:ADC1 turns [0x12CF] into a one-bit mask in R2A (code 2 -> bit 1, 4 -> bit 2, 6 -> bit 3, 8 -> bit 4) and 8:A66B jumps past on bit 4, so 3 members (FACT). Role: not traced yet. [role not traced yet]

## 24. 9:5FDD and 9:60D9

- **1:569E** -> f_569e. Calls 9:61A9 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:61A9 (26B5, Y signed): Y to R40, the signed term combined in 9:630C into byte 0x169A. Role: not traced yet. [role not traced yet]
- **1:56B2** -> f_56b2. Calls 9:61DB (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:61DB (26B5, Y signed): Y to R40, the signed term combined in 9:630C into byte 0x169B. Role: not traced yet. [role not traced yet]
- **1:56C6** -> f_56c6. Calls 9:620D (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:620D (26B5, Y signed): Y to R40, the signed term combined in 9:630C into byte 0x169C. Role: not traced yet. [role not traced yet]
- **1:56DA** -> f_56da. Calls 9:6242 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:6242 (26B5, Y signed): Y to R40, the signed term combined in 9:630C into byte 0x1694. Role: not traced yet. [role not traced yet]
- **1:56EE** -> f_56ee. Calls 9:626D (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:626D (26B5, Y signed): Y to R40, the signed term combined in 9:630C into byte 0x1695. Role: not traced yet. [role not traced yet]
- **1:5702** -> f_5702. Calls 9:6298 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:6298 (26B5, Y signed): Y to R40, the signed term combined in 9:630C into byte 0x1696. Role: not traced yet. [role not traced yet]
- **1:5716** -> f_5716. Calls 9:61C1 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:61C1: Y plus a table byte [0x1697-0x1699] (plus R30 or R32 on some), combined with R40, R34 and [Re2+5B] in 9:630C; high byte to 0x169A. Role: not traced yet. [role not traced yet]
- **1:572A** -> f_572a. Calls 9:61F3 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:61F3: Y plus a table byte [0x1697-0x1699] (plus R30 or R32 on some), combined with R40, R34 and [Re2+5B] in 9:630C; high byte to 0x169B. Role: not traced yet. [role not traced yet]
- **1:573E** -> f_573e. Calls 9:6225 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:6225: Y plus a table byte [0x1697-0x1699] (plus R30 or R32 on some), combined with R40, R34 and [Re2+5B] in 9:630C; high byte to 0x169C. Role: not traced yet. [role not traced yet]
- **1:5752** -> f_5752. Calls 9:625A (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:625A: Y plus a table byte [0x1697-0x1699] (plus R30 or R32 on some), combined with R40, R34 and [Re2+5B] in 9:630C; high byte to 0x1694. Role: not traced yet. [role not traced yet]
- **1:5766** -> f_5766. Calls 9:6285 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:6285: Y plus a table byte [0x1697-0x1699] (plus R30 or R32 on some), combined with R40, R34 and [Re2+5B] in 9:630C; high byte to 0x1695. Role: not traced yet. [role not traced yet]
- **1:577A** -> f_577a. Calls 9:62B0 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:62B0: Y plus a table byte [0x1697-0x1699] (plus R30 or R32 on some), combined with R40, R34 and [Re2+5B] in 9:630C; high byte to 0x1696. Role: not traced yet. [role not traced yet]
- **1:57AE** -> f_57ae. Calls 9:6192 (routine 9:60D9, task 81@8:914e). Input: 0x017A (R7B = R79 - R7D clamped at 0, written 8:4870). 9:6192: Y to [0x168A] and [0x168C]. Role: not traced yet. [role not traced yet]
- **1:57C2** -> f_57c2. Calls 9:617D (routine 9:60D9, task 81@8:914e). Input: 0x017A (R7B = R79 - R7D clamped at 0, written 8:4870). 9:617D: Y to [0x1684] and [0x1686]. Role: not traced yet. [role not traced yet]
- **1:57DE** -> f_57de. Calls 9:60E4 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:60E4 (R59 bit 3): Y to R30, an adder of the 9:61B5-62B9 sums. Role: not traced yet. [role not traced yet]
- **1:57F2** -> f_57f2. Calls 9:60F0 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:60F0 (R59 bit 3): Y to R32, an adder of the 9:61B5-62B9 sums. Role: not traced yet. [role not traced yet]
- **1:6200** -> f_6200. Calls 9:61B5 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:61B5: Y to R34, a term combined in 9:630C into byte 0x169A. Role: not traced yet. [role not traced yet]
- **1:6214** -> f_6214. Calls 9:624E (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:624E: Y to R34, a term combined in 9:630C into byte 0x1694. Role: not traced yet. [role not traced yet]
- **1:6228** -> f_6228. Calls 9:61E7 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:61E7: Y to R34, a term combined in 9:630C into byte 0x169B. Role: not traced yet. [role not traced yet]
- **1:623C** -> f_623c. Calls 9:6279 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:6279: Y to R34, a term combined in 9:630C into byte 0x1695. Role: not traced yet. [role not traced yet]
- **1:6250** -> f_6250. Calls 9:6219 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:6219: Y to R34, a term combined in 9:630C into byte 0x169C. Role: not traced yet. [role not traced yet]
- **1:6264** -> f_6264. Calls 9:62A4 (routine 9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:62A4: Y to R34, a term combined in 9:630C into byte 0x1696. Role: not traced yet. [role not traced yet]
- **1:6EC4** -> f_6ec4. Calls 9:6018 (routine 9:5FDD, task 81@8:914e). Input: R28 as formed at 9:5FE1-6005. 9:6018: Y to R34, then 1:6F10 - Y (9:602D). Role: not traced yet. [role not traced yet]
- **1:6EEC** -> t81_1693_row. Calls 9:6108 (routine 9:60D9, task 81@8:914e). Input: 0x1693 ([Rea+13], written 9:6051). 9:6108: Y to R28, the 4.4 row. [traced]
- **1:6EFC** -> t81_tp_col_6efc. Calls 9:606D,9:60FC (routine 9:5FDD,9:60D9, task 81@8:914e). Input: 0x017B (high byte of R7B). 9:606D and 9:60FC: Y to R26, the 4.4 column (ldw R34,R26). [traced]
- **1:6F10** -> f_6f10. Calls 9:6024 (routine 9:5FDD, task 81@8:914e). Input: as 1:6EC4. 9:6024: Y - 1:6EC4 into R38. Role: not traced yet. [role not traced yet]
- **1:6F38** -> f_6f38. Calls 9:5FFC (routine 9:5FDD, task 81@8:914e). Input: 0x118F (high byte of [0x118E], filtered at 8:3CFC). 9:5FFC: Y subtracted from R28 (= byte 0x07C1 x [Re2+1C] x [Rfc+31C] x [0x12A0] scaled). Role: not traced yet. [role not traced yet]
- **1:6F48** -> t81_102d_row_6f48. Calls 9:6079 (routine 9:5FDD, task 81@8:914e). Input: 0x102D ([Rde+AD], written 0:ADE7: high byte of 4 x [0x118E] x [0x12A0], clipped to 0xFF). 9:6079: Y to R28, the 4.4 row. [traced]
- **1:6F5C** -> t_6f5c. Calls 9:6093 (routine 9:5FDD, task 81@8:914e). 9:6093 (27FD signed, 10 columns, 4.4): cell sign-extended x word [0x12A0] (sml2w). Role: not traced yet. [role not traced yet]
- **1:6FC0** -> t_6fc0. Calls 9:60BA (routine 9:5FDD, task 81@8:914e). 9:60BA (27FD signed, 10 columns, 4.4): cell sign-extended x word [0x12A0] (sml2w). Role: not traced yet. [role not traced yet]
- **1:7024** -> t_7024. Calls 9:6122 (routine 9:60D9, task 81@8:914e). 9:6122 (2802, 10 columns, 4.4): cell to [0x1697]. Role: not traced yet. [role not traced yet]
- **1:7088** -> t_7088. Calls 9:6139 (routine 9:60D9, task 81@8:914e). 9:6139 (2802, 10 columns, 4.4): cell to [0x1698]. Role: not traced yet. [role not traced yet]
- **1:70EC** -> t_70ec. Calls 9:6150 (routine 9:60D9, task 81@8:914e). 9:6150 (2802, 10 columns, 4.4): cell to [0x1699]. Role: not traced yet. [role not traced yet]

## 25. 9:6344

- **1:6278** -> t81_tp_col_6344. Calls 9:6390 (routine 9:6344, task 81@8:914e). Input: 0x017A (R7B = R79 - R7D clamped at 0, written 8:4870). 9:6390: Y to R34, the 8.8 column. [traced]
- **1:6294** -> t81_tprate_row_6344. Calls 9:639C (routine 9:6344, task 81@8:914e). Input: 0x13DC ([Re4+5C] = R7B/2 - filtered R7B/2, written 9:6366). 9:639C (270D, X signed): Y to R36, the 8.8 row. [traced]
- **1:62B0** -> t_62b0. Calls 9:63AF (routine 9:6344, task 81@8:914e). 9:63AF (2814, 8 columns, 8.8), R56 bit 4 set (R46 = 0x135A), run when byte 0x102D exceeds [Rfc+77] or other conditions (9:6372-6382): cell compared with [0x12DA] (9:63B4). Role: not traced yet. [role not traced yet]
- **1:62F0** -> t_62f0. Calls 9:63AF (routine 9:6344, task 81@8:914e). 9:63AF (2814, 8 columns, 8.8), R56 bit 4 clear (R46 = 0x139A), run when byte 0x102D exceeds [Rfc+77] or other conditions (9:6372-6382): cell compared with [0x12DA] (9:63B4). Role: not traced yet. [role not traced yet]

## Census corrections and open points

- 1:535E and 1:53FE (census) are the gear-code-0 bases of their arrays; the members read start at 1:537E and 1:540E (section 14).
- The stride-10 sets read by 8:AEA2 (1:5806 ... 1:5A2A) and 1:5C54 use offsets 0/20/40 only (even gear codes): 3 members of 10 byte pairs each, not 6 of 5 (sections 20, 22).
- 1:2A60: 3 tables of 6 x 6 (downshift path, gear codes 2-6), not 4 (section 14). Member counts of 1:531E, 1:534E, 1:535E, 1:53FE, 1:76E0, 1:7764 are 3 for the same reason; INFERENCE (the gear-code range of the path), spacing agrees.
- The gear byte 0x12CB has no direct writer in the listing; its coding (2n for gear n) is INFERENCE.
- 1:3896 is reached only through 9:90B7, which no task reaches statically.
- Roles left open (not traced yet): every task-81 entry except the torque-ratio curve, the solenoid tables and the normalisers; tasks 12, 16, 18, 29/6, 32, 52, 54, 70, 83, 87; task 39; 9:8649 of task 69.
