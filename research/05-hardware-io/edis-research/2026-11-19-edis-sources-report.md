EDIS-4/6/8 BEHAVIOUR: RESEARCH REPORT FOR AN EDIS EMULATION
Nothing in the repo was edited. Copies of every fetched source are in the scratch folders:
- /private/tmp/claude-501/-Users-matthew-Development-Personal/2885fd0b-b2a1-44ca-bb0d-be4f7d167239/scratchpad/edis/raw/ (web pages and patents as text; mick_edis.pdf)
- /private/tmp/claude-501/-Users-matthew-Development-Personal/2885fd0b-b2a1-44ca-bb0d-be4f7d167239/scratchpad/edis/ext/ (MS3 firmware source, ox5 README)
- /private/tmp/claude-501/-Users-matthew-Development-Personal/2885fd0b-b2a1-44ca-bb0d-be4f7d167239/scratchpad/edis/pdftxt/ (local PDFs converted with pdftotext)

=====================================================================
0. SOURCES, RANKED (higher rank wins a conflict)
=====================================================================
A1 [P874] Ford US 4,922,874 (DeBiasi/Boyer, filed 1989): defines PIP/SAW, the SAW formula, the accumulator and the decode. https://patents.google.com/patent/US4922874A/en
A1 [P676] Ford US 5,014,676 (filed 20 Mar 1989): pin list for the "high data rate DIS" module, PIP definition, SAW read point, repetitive (multi) spark. https://patents.google.com/patent/US5014676A/en
A1 [A9L] A9L disassembly at emulator/testdata/A9L_lst.txt. This is real strategy code with a live EDIS ("HIDRES") branch.
A2 [GUFB] GUFB strategy book (research/10-sources/pdfs/GUFB-strategy-book.txt, "Copyright 1989 FoMoCo"), section "HIGH DATA RATE ELECTRONIC SPARK (HIDRES) SYSTEM", lines 23696-23895. It describes the "HESC module".
A2 [XDF] research/10-sources/GUFB.xdf. Community definitions give names and addresses only.
A3 [P778] Ford US 4,661,778 "Ignition diagnostic monitor". This is the TFI-era idea, not EDIS.
B [BG] Bowling & Grippo bench tests on an EDIS-8, http://www.bgsoflex.com/mjl/mjl_edis_summary.html. [MM] MegaManual, https://www.megamanual.com/ms2/EDIS.htm (same authors, extended).
B [DAI] dainst / Perry, http://www.dainst.com/info/edis/edis.html (fetched OK this time; also a PDF copy at mickaircraft.com). It paraphrases P874.
B [ASL] https://wiki.autosportlabs.com/Ford_EDIS_technical_information
B [MSX] MS-Extra ignition manual, https://www.msextra.com/doc/ms1extra/MS_Extra_Ignition_Hardware_Manual.htm. Archived MSnS-extra EDIS pages: web.archive.org/.../megasquirt.sourceforge.net/extra/{findedis-euro,edis-hardware,setup-edis}.html
B [MS3SRC] MS3 firmware, github.com/onesk/ms3-source: ms3/ms3_ign_in.c lines 4999-5049; ms3/ms3_ign.c line 1778.
B [VSP] Motor Age article, https://www.vehicleservicepros.com/industry-news/article/53089901/ford-distributorless-ignition-system-2015-04-07
C [EECT] eectuning.org forum t=1949 p.4: A9L-family EDIS conversion with measured SAW widths. [RS] therangerstation.com 3-digit code list. [CLOUD] Cloud eectch98 (local PDF), lines 5504-5510.

The "HESC module" in [GUFB] is an early form of production EDIS. This is INFERENCE: both use a 36-1 wheel, a 10° BTDC default, PIP synthesised at 10° BTDC and the same SAW transfer function, and change log 0-001 ties it to "CT-20". Every claim taken from [GUFB] HIDRES therefore carries an INFERENCE qualifier where it describes production EDIS behaviour.

=====================================================================
1. CRANK WHEEL, MISSING TOOTH, VRS
=====================================================================
- FACT [P874]: "teeth ... spaced at 10° intervals (i.e., the crank marker interval is 10°) except for a missing tooth area". [P676] calls it "a crank mounted 35 tooth timing wheel which has a tooth every 10 degrees, with one tooth missing", i.e. 36-1.
- FACT [P874]: "The sensor 48 is arranged to be opposite missing tooth area 47 when the engine position is at 90° BTDC for engine cylinder #1 in a four cylinder engine ... Engines with six and eight cylinders would require the missing tooth be located at 60° BTDC and 50° BTDC, respectively." This agrees with [DAI], [ASL], [MM] and [VSP] (4/6/8 = 90/60/50). [MM] says the same in teeth: with cylinder 1 at TDC, the gap is 9, 6 or 5 teeth ahead of the sensor.
- FACT [P874]: tooth numbering counts down to each TDC: "the tooth corresponding to cylinder #1 top dead center is numbered zero". So tooth k sits at 10k° BTDC of the next TDC.
- FACT [BG]/[MM], bench: a tooth centre is the negative-going zero crossing. The input arms at about +0.5 V and triggers at the zero crossing. [DAI] instead says it "fires on the falling zero crossing ... at -300mv". Gap is 0.030-0.060 in (0.75-1.5 mm) [MM]. [VSP] gives about 1.5 V p-p at cranking.
- Side note, FACT conflict: for 10 cylinders, [DAI]/[MM] give 26° BTDC on 36-1, while [VSP] gives "40-tooth wheel, missing tooth at 36 degrees BTDC". Not needed here.
- INFERENCE: on EDIS-6 the gap sits where tooth 6 (60° BTDC) of the cylinder 1/5 TDC position should be. On EDIS-8 it sits at tooth 5 (50° BTDC) of the 1/6 position. That is inside the decode range for 50-57.5° advance (EDIS-6) and 40-50° (EDIS-8), so the module must synthesise that marker. How it does so is UNKNOWN (scope item 11). On EDIS-4 the gap (tooth 9) is outside the decode range.

=====================================================================
2. PIP OUTPUT TO THE EEC
=====================================================================
- FACT [P676] pin list: "PIP - (O) Synthesized PIP signal of 50% duty cycle with rising edge at 10 degrees BTDC of each cylinder."
- FACT [P874]: "The PIP signal occurs at 10° before top dead center (BTDC) for each cylinder to additionally provide a default spark timing."
- FACT [GUFB], HESC (INFERENCE that this equals EDIS): "a synthetic 50% duty cycle with the low-to-high transition occuring at 10 degrees BTDC and a high-to-low transition occuring at 100 degrees BTDC for each cylinder". On a 4-cylinder that is 80° ATDC of the previous cylinder, i.e. 90° high and 90° low.
- Pulses per rev: one per cylinder event, so N_cyl/2 per crank rev. EDIS-4 = 2/rev, EDIS-6 = 3/rev, EDIS-8 = 4/rev.
  - FACT from P676 ("each cylinder").
  - FACT [BG]: "for an EDIS-8 module, there will be four complete cycles of the PIP waveform for evey 360 degrees crankshaft ... An EDIS-6 will yield three PIP cycles ... and an EDIS-4 gives two."
  - FACT [A9L] code: table at 0x2A32/0x2A34/0x2A36 = 0x2D0/0x1E0/0x168 = 720/480/360 quarter-degrees per PIP, i.e. 180°/120°/90°, indexed by PIPsC (0x9E61 = 8 on A9L, PIPs per 720°) at 0x2B52.
  - FACT [XDF]: DEGPIP 0x9AAA "90 = 8 cylinder, 120 = 6 cylinder, 180 = 4 cylinder".
- CORRECTION to the corpus (technical-notes.md §4.2, signal-characteristics.md row PIP, tables.md): "EDIS synthesizes a PIP square wave to the EEC: 2 pulses per revolution" is wrong for EDIS-6 (3/rev) and EDIS-8 (4/rev). It is right only for EDIS-4. FACT, from the sources above. The error comes from Cloud eectch98 line 5505: "The EDIS converts the 36-1 into a 2 pulses/rev 50% duty cycle square wave". That passage contradicts itself, because the next sentence says the EEC "only gets timing data every 90 degrees" (V8 = 4/rev).
- Frequency: f = RPM/60 × N_cyl/2. At 1000 rpm that is 16.7 / 25 / 33.3 Hz for 4/6/8 cylinders. INFERENCE (arithmetic).
- CONFLICT on the edge-to-angle relation:
  - (a) Ford [P676], [P874], [GUFB]: rising edge = 10° BTDC, 50% duty.
  - (b) [BG]/[MM]: "when this signal ... transistions from +12V to ground, one of the ignition coils are firing", and [MM] adds "The duration of the PIP signal is based on the desired coil dwell period".
  - (c) [DAI]: "The PIP signal is emitted at the TDC of the cylinder."
  - Ranking favours (a). INFERENCE: (b) may describe the signal after an inverting MegaSquirt/MegaJolt input stage. [MM] tells users to set "Ignition Input Capture to 'Rising Edge'" on the opto/Hall input, and [MS3SRC] fires SAW 64 µs after the captured edge with the comment "send at 64us atdc <--- this doesn't work because PIP doesn't happen at TDC". Unresolved, so UNKNOWN: scope item 1.
- No signature PIP: [EECT] (waren): "the PIP generated by the EDIS does not have a signature 'short' pulse to ID #1". INFERENCE: sequential EDIS strategies need a CID input. A9L has Hpcid at 0x9E66 and Hp_cidsel at 0x9E67 (VR vs Hall), and the [XDF] describes them as "e.g. for an EDIS conversion".
- EDIS-6 falling edge at 50% would be at 50° ATDC (70° BTDC of the next cylinder, tooth 7). INFERENCE. EDIS-8 at 50% would fall at 35° ATDC, which is between teeth, so whether its duty is exactly 50% is UNKNOWN.
- Electrical: about 12 V square, "like a Hall sensor signal (positive only square wave)" [MM]/[BG]. Referenced to IGN GND [P874]. Thresholds and pull-up location: UNKNOWN.

=====================================================================
3. SAW (Spark Angle Word)
=====================================================================
3.1 Formula, range, resolution
- FACT [P874]: SAW = ZTDC − ST·T·2^x/CMI, with ZTDC = 1536 µs, T = 4 µs (250 kHz), x = 6, CMI = 10°. This gives "SAW=1536-ST * 25.6". "Each 10° difference ... 256 microsecond", and 4 µs = 5/32°.
- FACT [P874] range: "57.5° BTDC to 10° ATDC", 64-1792 µs.
- FACT [P676] states "between 64 and 1972 microseconds". INFERENCE: a typo for 1792.
- FACT [BG], EDIS-8 bench: they measured 59° down to 0°. [MM] adds "60° would be a pulse width of zero, and the previous SAW would be used". This conflicts with Ford's 57.5/−10. UNKNOWN: scope item 6.
- FACT [A9L] 0x2AEA-0x2B1E (only when Hphidres≠0):
  - R54 = spark(¼°) × −64 / 10 + 0x604, so Sapw = 1540 − 25.6·deg µs.
  - Clipped to 0x44..0x704 = 68..1796 µs.
  - Stored as Sapw [R74+1E].
  - FACT [GUFB] agrees: "SAPW = 1540 - ((256 * "desired_spark") / 10) ... 68 usec <OR= SAPW <OR= 1796 usec", with the limit "(-10 to +57.5)".
  - INFERENCE: the extra 4 µs (one module clock) may cover driver or Schmitt delay or truncation in the module's counter. That is not shown anywhere.
- FACT [A9L] 0x2B26-0x2B30: Spout_low_time = Sapw × 0x6AAB / 65536. This converts µs into 2.4 µs HSO ticks.
- Field measurement, [EECT] (Carl, A9L-family EEC with the EDIS flag set): "At idle with around 20* timing I measured 900.9 micro seconds ... at 36.5* ... 563.06". These fit the formula to within a few degrees. The SAW came out of the EEC's SPOUT driver at about 12 V and the EDIS accepted it.

3.2 How EDIS decodes it (FACT [P874], with derivation)
- The SAW input goes through a Schmitt trigger and gates a 250 kHz clock into a counter. Q1-Q9 are read. "Q10 ... overflow ... preventing further clock signals".
- At the read point the module reads the count and resets the counter.
- 16 bits read. Bit B8 is the highest valid bit. "If all other bits in byte 2 are not zero, the pulse accumulator value is invalid and the default spark advance of 10° BTDC will be invoked."
- Shift left 2. Byte 2 = whole 10° markers; byte 1 = the fraction.
- "the last crank marker to pass prior to a valid spark angle is marker #6". The target marker is 6 − whole.
- After that marker, "the fractional portion of an additional interval until the next expected crank marker ... is counted out". [DAI] adds that the fraction counter's "period ... is 1 tooth period at the given RPM".
- Derived algorithm, INFERENCE but checked against the endpoints:
  - count = floor(width / 4 µs)
  - whole = count >> 6
  - frac = (count & 63) / 64
  - marker M = 6 − whole
  - fire at marker M + frac × last tooth period
  - advance = 60 − count × 10/64
  - Checks: 1536 µs → count 384 → M = 0, frac 0 → TDC. 64 µs → count 16 → M = 6, frac 0.25 → 57.5° BTDC. 1792 µs → count 448 → M = −1 → 10° ATDC.
  - Consequence: under acceleration the fractional part is timed with the previous tooth period, so a small timing error is expected.

3.3 When the EEC sends it, and the window
- FACT [P874]: "a read period is established as a fixed time segment of approximately 10 microseconds at or near 10° after top dead center (ATDC)". The communication period "can occur substantially at any time during a cylinder event other than when a previous spark advance word is being read or the accumulator is being cleared". Claim 2: read "begins at about 10 degrees after top dead center".
- INFERENCE: [DAI]'s "SAW is communicated ... approximately 10us after 10° ATDC" misreads the 10 µs read period above.
- FACT [P676]: the SAW is "sent ... in a time window prior to the next cylinder event" and "read into memory at 10 degrees ATDC of the present cylinder event ... used to set the time at which the spark is to occur for the next cylinder firing". Also: "Spark advance for the upcoming cylinder event (SAW) is read in at 10 degrees ATDC of the previous cylinder event."
- FACT [GUFB]: "up_transition_time = LAST_HI_PIP + (30 * ENGCYL / 360) * DT12S ... 30 is the number of degrees after PIP up-edge to start pulsewidth". Then "low-to-high transition of the SPOUT line to occur at 20 degrees ATDC of each cylinder followed by a high-to-low transition SAPW microseconds later".
- FACT [A9L] 0x2B34-0x2B3D: the start offset is PIP period × [PIPsC + 0x2A34]. The table words are 0x2A38 = 0x2AAB (1/6), 0x2A3A = 0x4000 (1/4) and 0x2A3C = 0x5555 (1/3), for PIPsC 4/6/8. That is 30° after the PIP rising edge for 4, 6 and 8 cylinders alike. The reference is Prev_PIP_time.
- FACT [BG]/[MM]: "the SAW pulse must be synchronized with the PIP negative-transitioning pulse ... SAW should be initiated a short period after the falling edge". [MS3SRC] starts SAW 64 µs after its captured edge. [MM] concedes "there is some uncertainty over the exact timing relationship".
- INFERENCE: both conventions put the SAW after the 10° ATDC read and before the next one.
  - Window from 20° ATDC to the next 10° ATDC = 170° / 110° / 80° (4/6/8 cylinders).
  - The longest normal SAW (1796 µs) still fits up to about 15,800 / 10,200 / 7,400 rpm.
  - With the +2048 µs multispark offset (about 3844 µs), a 6-cylinder fits only up to about 4,770 rpm.
  - [P874] explains the decreasing transfer function this way: high advance (short pulse) goes with high rpm.
- INFERENCE: a SAW that spans the read point gets split. Part of it is read and the rest lands in the next accumulation, which means wrong (too much) advance. The emulator should reproduce this so that strategy timing bugs show up.

3.4 Latency (INFERENCE from P676 + GUFB + A9L)
- The EEC computes from data around PIP(n), which rises at 10° BTDC of cylinder n.
- SAW starts at 20° ATDC n. The module reads it at 10° ATDC of n+1 and uses it for the spark of n+2.
- From the PIP that started the calculation to the spark it controls is about 2 cylinder events: 360° (4-cyl), 240° (6-cyl), 180° (8-cyl).
- [P676]: "Once a valid SAW pulse is decoded, it is normally applied to the next occurring spark interval" [P874]. Scope item 4.

3.5 Missing or invalid SAW, and LOS
- FACT [P874]: "if a single invalid SAW pulse is decoded, the most recent valid SAW value will be used. If invalid SAW pulses continue to be accumulated, the ignition module will assume the programmed default value of 10° BTDC." Out-of-range widths map to 10° BTDC (FIG 3 regions 31/32), and there are guard bands.
- FACT [P676]: "Pulse widths of SAW greater or less than pre-established limits are treated as errors and the previous valid target is executed until overridden by a new value or a default target is invoked."
- FACT [GUFB], HESC: "If the SPOUT line remains in either a high or low state for more than one PIP period or if the pulsewidth ... is outside the clip limits, the HESC module will assume an EEC-IV processor failure and revert to spark placement at 10 degrees BTDC."
- FACT [DAI]: "MUST receive a SAW signal ... within 5 cylinder events". [MM]: "up to a half second or so".
- Result: four competing LOS-entry rules. The exact count or time is UNKNOWN (scope item 5). LOS timing of 10° BTDC is FACT from all sources. [GUFB] notes it is the "same as PIP".
- FACT [MM], single source: with no SAW, below about 400 rpm "the EDIS ... will start at almost TDC and as rpm increases towards 400 the ignition point will approach 10° BTDC". Scope item 9.

=====================================================================
4. MULTI-SPARK (repetitive spark)
=====================================================================
- FACT [P676]:
  - "a pulse width of length 2048 ±64 micro seconds" is the code that enables it ("typically at crank").
  - After it is validated, the EEC "can stop or restart repetitive spark mode by removing or adding the 2048 micro second offset".
  - The mode applies when "a SAW is received with 2048 us added ... and engine speed is less than 1200 RPM's".
  - "A repetitive spark SAW received without a prior valid repetitive spark code will be judged in error ... 10 degree ... default".
  - "A repetitive spark SAW received above 1200 RPM will be treated as an out of range SAW."
  - "Typically, up to four sparks"; "allowed only below 1000 RPM".
  - "The final spark ... begins no later than top dead center"; the burst stops at TDC or after 4 sparks.
  - "the crank angle over which the sparking occurs can be stretched from only about five degrees to about 30 degrees at an idling engine speed".
  - Re-dwell table: after a 300 µs spark, use 3·TD'/8 of re-dwell (also 200 µs→TD'/4, 500→TD'/2, 750→5TD'/8).
- FACT [P676]: "The SAW timer circuit is so constructed to return the same value of significant bits ... for SAW pulses lengthened by 2048 microseconds." This contradicts [P874], where Q10 overflow stops the count. Which one the production module does is UNKNOWN (scope item 6). The emulator should make it configurable.
- FACT [DAI]: "lengthened by 2048us on 4/6/8 cylinder units, and 1024us on 10 cylinder ... up to 3 sparks". The ECU "enables the MSD below 1800RPM" on the 1990 1.9L.
- FACT [VSP]: "two or three times during each firing event".
- FACT [MS3SRC] lines 5032-5040: the first SAW is 2048 µs, then SAW+2048 below 1200 rpm.
- FACT [MSX]/[MSnS archive]: multispark support depends on the module. "If the timing is locked to 10BTDC then the module is not compatible." 91AB-12K072-AA (EDIS-4) is marked "known to support multispark". Support on EDIS-6 90GB-12K072-AB is UNKNOWN.
- Summary of conflicts: rpm limit 1000/1100 (MSX citing the patent)/1200/1800; spark count 3 vs 4.

=====================================================================
5. DWELL
=====================================================================
- FACT [P676]: the module handles "determining coil turn-on for zero excess dwell".
- FACT [P874]: coils "are energized under control of module 11, both as to duration of current flow ... (i.e., dwell) and the time of termination".
- FACT [ASL] scope: "active current limiting ... will automatically adjust dwell time to charge the coil primary up to the pre-determined current limit". Two primaries in parallel gave half the dwell.
- FACT [VSP]: "primary current is limited to 6.0 to 6.5 amps".
- FACT [GUFB]/[A9L]: with HIDRES the EEC turns off its own dwell calculation (the "Dwell Calculation" item in the GUFB list). A9L 0x2848 skips Calc_dwell when Hphidres≠0.
- Dwell versus rpm/voltage, and the time to the current limit: UNKNOWN (scope item 10).

=====================================================================
6. CRANKING AND SYNC
=====================================================================
- FACT [DAI]: "The first thing the EDIS module does is sync up to the missing tooth ... if ... the counter loses sync ... the module will attempt to resync."
- FACT [P874]: "The non-occurrence of an expected zero crossing indicates the presence of the missing tooth area".
- FACT [GUFB], HESC: "SPOUT is initialized low on EEC-IV processor power-up and will remain low through CRANK and UNDERSPEED engine modes causing spark to be delivered at 10 degrees BTDC." Also "PIP echoed SPOUT during CRANK and UNDERSPEED" is disabled with HIDRES.
- FACT [A9L] confirms the EEC side:
  - 0x213B (init) and 0x3DE0 (stall) send HSO table 0x229E (Do_CmdP, command 0xC5) when Hphidres≠0.
  - 0x28CF: different underspeed path.
  - 0x29A8: early return, so no PIP-echoed SPOUT.
- UNKNOWN: how many teeth or revolutions before the first PIP and the first spark, and whether any PIP or spark comes before sync.
  - INFERENCE: neither comes before the first gap is seen. PIP is placed by counting teeth from the gap: [DAI] "When the number of teeth required passes the VR sensor, the EDIS module emits the PIP".
  - Worst case is a little over 1 rev. MS firmware (not Ford) finds the gap at more than 1.5× the previous tooth period [MSX].
- FACT [P676]: the 2048 µs code is "typically at crank", so a multispark-capable strategy sends one SAW while cranking.

=====================================================================
7. IDM AND CTO
=====================================================================
7.1 Module side (EDIS)
- FACT [DAI]: "The EMF flyback from the coil then triggers the IDM ... and causes it to emit a tach pulse". "processes this into a 512us pulse on the IDM line during operation". With key on and engine stopped, "emits a 64us pulse every 262.144ms".
- INFERENCE: 512 µs = 128 × 4 µs and 262.144 ms = 65536 × 4 µs, so both come from the 250 kHz module clock. The KOEO pulse is probably a timer-overflow heartbeat.
- FACT [P676]: the module "generates an ignition diagnostic monitor signal (IDM)". "IDM - (O) This signal drives the tachometer and passes diagnostic information to engine control module 16 through a series of variable pulse width codes." In error cases it will "send out-of-range SAW codes to engine control module". So pulse width carries fault codes; the widths themselves are UNKNOWN.
- FACT [VSP]: after turn-off "it looks for the 'flyback' voltage spike ... called the ignition diagnostic monitor (IDM) ... also used to generate a clean tachometer output (CTO) ... If the flyback voltage is not detected, it will notify the PCM".
- Rate: one IDM pulse per coil firing, i.e. one per PIP in normal mode. INFERENCE from [DAI] and wasted spark (one coil per cylinder event). Whether multispark gives one IDM pulse or one per spark is UNKNOWN.
- Polarity, voltage and output stage: UNKNOWN.
- CTO: EDIS-4 pin 11 only (FACT [DAI]). On EDIS-6 pin 11 is coil 2 and on EDIS-8 pin 11 is coil 3, so they have no CTO pin (FACT, same tables).

7.2 Strategy side (what EEC-IV does with IDM)
This is TFI-era logic. Whether EDIS strategies use the same logic is INFERENCE.
- FACT [GUFB] lines 69326-69541: "checks if time since last pip (TSLPIP) and time since last idm (TSLIDM) have exceeded a calibrated timeout period". "If a pip fault has been detected, software bypasses the IDM test". The IDM timer restarts on the "VBATT-->GND transition" of the buffered tach. The test is filtered by event counters and leads to code 18.
- FACT [XDF] addresses and [GUFB] book values:

| Name | Address | Value | Meaning |
|---|---|---|---|
| VIDMTM | 0x8ED2 | 130 ms | IDM fault timeout |
| VLORPM | 0x8ED4 | 500 rpm | minimum rpm for PIP/IDM test |
| VIDMST | 0x8ED0 | 4 | bypass after PIP recovery |
| VPIPTM | 0x8ED6 | (not given) | PIP timeout |
| IDMLVL | 0x8F30 | 200 | fault threshold |
| IDMUP | 0x8F46 | 100 | fault upcount |
| C14LVL / C14UP | 0x8F1B / 0x8F31 | (not given) | PIP fault code 14 |

The values in the A9L bin may differ from the book; I did not check them.
- FACT: A9L wiring puts IDM on HSI7 (emulator/src/harness.rs:115 comment; emulator/src/engine.rs pins::IDM = 7). The current emulator sends one IDM edge pair per SPOUT.
- [P778] and the GUFB tach drawing describe TFI coil-negative IDM. That is not the EDIS 512 µs logic pulse.
- FACT [RS]: later 3-digit EEC-IV codes report per-coil faults: 215/216/217 "Primary circuit failure – ignition coil 1/2/3", 238 coil 4, 212 tach/IDM, 213 "SPOUT or SAW circuit open or shorted". INFERENCE: those strategies decode IDM width codes or relate missing IDM to coil order. UNKNOWN whether the 1GAA/BABY (BOA) strategy does either.

=====================================================================
8. COILS, PAIRING, FIRING ORDER
=====================================================================
- FACT [DAI]: coil pins are 4-cyl 10/12, 6-cyl 10/11/12, 8-cyl 8/9/11/12. "the complementary coils are connected to the cylinders that are 180 degrees apart in the firing order". [MM] says the same as "360°" of a 720° cycle; both mean opposite positions in the firing order.
- FACT [MM], single source for drive order:

| Module | Coils (pins) | Firing sequence |
|---|---|---|
| EDIS-4 | A = pin 10, B = pin 12 | A, B ("Coil A fires 'first' (i.e., correct for cylinder #1)") |
| EDIS-6 | A = pin 10, B = pin 11, C = pin 12 | "the coils ... fire ACB" |
| EDIS-8 | A = pin 8, B = pin 9, C = pin 11, D = pin 12 | A, B, C, D (FACT [BG] bench: "round-robins") |

- EDIS-4 Zetec/CVH: firing order 1-3-4-2 was not re-sourced in this pass; [MM] gives it only as a generic example. Pairs 1/4 and 2/3 by the rule, so pin 10 = 1/4 and pin 12 = 2/3 (INFERENCE, matching [MM]'s worked example).
- EDIS-6 Cosworth BOA 24V: firing order 1-4-2-5-3-6 (weak source: rerev.com search snippet). Pairs 1/5, 4/3, 2/6. With A-C-B order: pin 10 (A) = 1/5, pin 12 (C) = 4/3, pin 11 (B) = 2/6. All INFERENCE. The OEM pack tower labels and harness mapping are UNKNOWN.
- EDIS-8: [DAI] example 1-3-7-2-6-5-4-8 gives pairs 1/6, 3/5, 7/4, 2/8.
- Vehicles:
  - FACT [MSX]/[MSnS-euro]: EDIS-6 on "up to 1995ish Mondeo V6 automatic" and "Ford/Cosworth Granada Scorpio 24v V6", part 90GB-12K072-AB. Wikipedia agrees for the Scorpio 24V.
  - EDIS-4 Europe: Fiesta XR2i 1.6, RS Turbo, Escort/Orion 1.6i (89FB-12K072-AC, 91AB-12K072-AA).
  - US: 4.0 Cologne Ranger/Explorer/Aerostar on EDIS-6; 4.6 Modular on EDIS-8; Escort 1.9 on EDIS-4.
  - Cologne 2.4/2.9 12V on EDIS-6: UNKNOWN. Nothing fetched shows it, so it should not be assumed.

=====================================================================
9. EEC-SIDE HOOK ALREADY IN THE CORPUS (A9L)
=====================================================================
- FACT [A9L] 0x9449: Hphidres = 0 ("High Data Rate Electronic Spark H/W present"). [XDF]: "HP_HIDRES - Used for an EDIS conversion".
- FACT [EECT]: setting this "EDIS scalor" to 2 or 3 made the EEC output SAW. At 0 the output was a PIP mirror and there was "NO spark advance".
- Branch sites (FACT): 0x213B, 0x2848, 0x289F, 0x28CF, 0x29A8, 0x2AB3, 0x2AEA, 0x3DE0.
- The SAW is the SPOUT HSO output (channel 5 in emulator/src/engine.rs).
- INFERENCE: patching 0x9449 to non-zero in an emulator copy of A9L gives a real Ford strategy driving SAW. The EDIS emulation can then be tested end to end before any BOA dump exists.
  - Fuel sync would still need Hpcid 0x9E66 / Hp_cidsel 0x9E67 and a CID input, or batch fire, because EDIS PIP has no signature.
  - The emulator's spark metric (SPOUT rising edge against the PIP rising edge) would need to change to measure pulse width in this mode.

=====================================================================
10. EMULATION MODEL (INFERENCE built from the FACTs above; every UNKNOWN is a parameter)
=====================================================================
Variant parameters:

| Parameter | EDIS-4 | EDIS-6 | EDIS-8 |
|---|---|---|---|
| Gap position (° BTDC of cyl 1) | 90 | 60 | 50 |
| Event angle | 180° | 120° | 90° |
| Coil order | [10, 12] | [10, 12, 11] | [8, 9, 11, 12] |

Behaviour:
- Tooth events every 10° except the gap. Sync on the gap, with a configurable count. No PIP before sync.
- PIP rises at 10° BTDC of each event and falls after half the event. Polarity is configurable.
- SAW accumulator: 4 µs counter gated by the SAW level. Latch and clear at 10° ATDC. Decode as in 3.2; the result applies to the next spark.
- Invalid SAW: hold the last valid value, then go to the 10° LOS default after N bad or missing reads (N configurable).
- Multispark: needs the 2048±64 code, the +2048 offset, rpm below 1200, up to 3-4 sparks, ending by TDC. Bit-9 behaviour configurable (P874 vs P676).
- Dwell: current-limit model, start = spark − t_charge(Vbatt).
- IDM: 512 µs pulse per firing, suppressed by a coil-open fault. KOEO heartbeat 64 µs every 262.144 ms. Optional width-code fault table.
- Signals: PIP → HSI0, IDM → HSI7, SAW ← HSO5.
- Low-rpm LOS taper below about 400 rpm as an option.

=====================================================================
11. UNKNOWNS NEEDING A SCOPE CAPTURE ON A REAL CAR
=====================================================================
Preferred bench: BOA EDIS-6 (90GB-12K072-AB) with channels on VR±, PIP, SAW, IDM, the coil A/B/C drives and a primary-current clamp.
1. PIP edge versus crank angle (needs a TDC reference): is the rising edge at 10° BTDC and 50% duty (Ford), or does it fall at spark with dwell-dependent width (B&G)? Do this in LOS and with SAW at several advances. Also EDIS-8 falling-edge placement.
2. PIP and SAW levels: PIP high and low voltage, where the pull-up is, rise time. SAW threshold (5 V vs 12 V drive) and the Schmitt hysteresis.
3. SAW read point: sweep the SAW start phase across the cylinder event and find the dead or glitch zone (expected about 10° ATDC).
4. Latency: step the SAW and count which spark changes (expected n+2 after the PIP the SAW followed).
5. LOS entry and exit: how many missing or invalid SAWs (or how long) before 10° BTDC, and how many valid ones to recover. Compare the 1-PIP, "continued", 5-event and 0.5 s claims.
6. Width handling: below 64 µs, 1792-2048 µs, 2048±64 µs, above 3840 µs, zero width. Guard-band edges. Effective range (57.5/−10 vs 59/0). Does bit 9 wrap (P676) or saturate (P874)?
7. Multispark on this module: is it supported, at what rpm cutoff, how many sparks, their spacing and the angle span? IDM count per burst.
8. IDM: polarity, voltage, width (512 µs?), KOEO heartbeat, widths for coil-open and out-of-range SAW faults, and whether a coil can be identified from IDM alone.
9. Cranking: teeth or revs to first PIP and first spark. No-SAW timing below 400 rpm (TDC rising to 10°?).
10. Dwell: dwell and current limit against rpm and battery voltage, both cranking and running.
11. Gap marker: on EDIS-6 sweep the advance from 50° to 57.5° and look for an error on coil A (cyl 1/5), where the gap replaces tooth 6.
12. BOA specifics: EEC pin numbers for PIP/SAW/IDM; which coil tower fires which cylinder; check the wheel is at 60° BTDC; whether 1GAA/BABY send the multispark code; how the strategy uses IDM (and which codes). The strategy questions need the J3 dump.

Cross-ref: research/05-hardware-io/open-questions.md item 15 (SAW sample window). Ford sources now give 10° ATDC and the GUFB/A9L send point (30° after the PIP rise), so a scope only needs to confirm them.