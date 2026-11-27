#!/usr/bin/env python3
"""RUTH R2, group D (r2-transmission.md): writes the traced names, gates and notes into the ledger.

usage: python3 -I r2d_apply.py <ledger.toml> <census.tsv> [--check]

Edits only the entries listed in SPEC (census rows of the transmission block and the five rows
the partition put with it), in place: name, x_name, used_when (tables), note, src and the
used_when / x_name labels. One SPEC row covers every member of its census row; the member's
suffix (gear code, mode index) is kept from the entry's old name. With --check nothing is
written: the script prints what would change and fails on a name the UI copy lint would refuse
(an address, a bracket, a flag bit or a banned word in a name, x_name or used_when;
emulator/ui/src/copy_lint.rs). Run once; a second run finds nothing to do.
"""
import csv
import re
import sys

NOTE = "r2-transmission.md"

# ---------------------------------------------------------------- gates (note text, used_when)
OFF = "; switched off on this calibration"
GATES = {
    "ctl": (
        "Gate (FACT): 8:ABF9-8:AC02 returns unless the transmission-control byte 1:36F3 is above 3 (here 00), so the pressure output stage 8:AC03-8:AC65, which writes device register 0x0F63, never runs (3426 passes of task 81).",
        "Electronic automatic transmission only" + OFF,
    ),
    "sol": (
        "Gate (FACT): 8:9F5B-8:9F62 leaves the solenoid routine at 8:9F9A unless the transmission-control byte 1:36F3 is above 3 (here 00); 8:A1FE is called only from 8:A12E, behind that test.",
        "Electronic automatic transmission only" + OFF,
    ),
    "dutyb": (
        "Gates (FACT): 0:A63D-0:A646 returns unless 1:36F3 is above 3 (here 00), and its only caller, 8:A40A, is inside 8:A1FE behind 8:9F62.",
        "Electronic automatic transmission only" + OFF,
    ),
    "pn": (
        "Gate (FACT): 8:A49A-8:A4A4 takes the park/neutral branch (8:AA00) while bit 5 of 0x14D8 is set, and it is set on every pass: the selector code 0x06FD keeps its power-up value 0x0E (table 1:7CCD), because its only writers, 8:4B86 and 8:4BDA, are in 8:4B07, called at 8:48BC only when 1:36F3 is 4 or more (here 00).",
        "Electronic automatic transmission, selector out of park and neutral" + OFF,
    ),
    "shiftev": (
        "Gate (FACT): 0:A934-0:A98F reaches the shift-event routines only after R85 bit 6, which 8:9B4C sets in the pass where the commanded gear 0x12CB changes. Here the selector code 0x06FD stays 0x0E (its writers are behind 1:36F3 >= 4 at 8:48B1), so 8:9B17-8:9B2C commands gear code 2 on every pass and no gear change happens.",
        "Electronic automatic transmission, at a gear change" + OFF,
    ),
    "sched": (
        "Gate (FACT): reached from 8:9AFE / 8:9B02 only with the selector one-hot 0x150E in a drive range (bit 3 or 4) or neutral (bit 5), 8:9AE0-8:9AF4, and the desired gear different from the commanded gear. Here the one-hot is bit 7 (park) on every pass: the selector code 0x06FD stays 0x0E, its writers being behind 1:36F3 >= 4 (8:48B1).",
        "Electronic automatic transmission, while a gear change is pending" + OFF,
    ),
    "man12": (
        "Gate (FACT): 8:967C-8:9693 reaches it only with the selector one-hot 0x150E in manual 1 or 2 (bit 1 or 2), gear code 8 and R85 bit 1. Here the one-hot is bit 7 on every pass (selector code 0x06FD fixed at 0x0E, its writers behind 1:36F3 >= 4 at 8:48B1).",
        "Electronic automatic transmission, a manual range selected in fourth gear" + OFF,
    ),
    "tcc": (
        "Gate (FACT): 8:AEAB-8:AEB5 skips the converter-clutch schedule when the gear code 0x12CB is below 4. Here it is 2 on every pass (8:9B17-8:9B2C: selector code 0x06FD fixed at 0x0E, its writers behind 1:36F3 >= 4 at 8:48B1).",
        "Electronic automatic transmission, second gear and above" + OFF,
    ),
    "pending": (
        "Gate (FACT): 8:A4F8-8:A52E reaches 8:A531 only when the desired gear 0x12CF differs from the commanded gear 0x12CB or a shift is in progress (R85 bit 7). Here both stay at code 2 (selector code 0x06FD fixed at 0x0E, its writers behind 1:36F3 >= 4 at 8:48B1).",
        "Electronic automatic transmission, during a gear change" + OFF,
    ),
    "engage": (
        "Gate (FACT): 0:A1F0 needs R87 bit 2, which 8:4904-8:4910 sets in the pass where the selector moves between park/neutral, forward and reverse (bits 4-6 of 0x14D8). Here the selector code 0x06FD never changes (its writers are behind 1:36F3 >= 4 at 8:48B1).",
        "Electronic automatic transmission, when a drive range is engaged" + OFF,
    ),
    "tftstart": (
        "Gate (FACT): 0:AEE4-0:AEEB and 0:AF15-0:AF18 need 8 start samples in the count 0x14D4. The count is raised only at 8:C8A2 in the fluid-temperature read 8:C71B, called at 8:CA7C only when 1:36F3 is 4 or more (here 00), so it stays 0.",
        "Electronic automatic transmission only" + OFF,
    ),
    "tccduty": (
        "Gate (FACT): 0:B1FE-0:B207 returns while the converter-clutch word 0x1242 equals its released value 1:51CC (0xFFE0). 8:B1EC-8:B1F1 loads that value whenever R84 bit 4 is set, and 8:B617 sets it on every pass here (8:B612, which clears it, never ran).",
        "Electronic automatic transmission, converter clutch applying" + OFF,
    ),
    "r59": (
        "Gate (FACT): 9:60E1 needs R59 bit 3, which 8:4147-8:4158 sets only when 1:51F4 is nonzero (here 00).",
        "",
    ),
    "tprate": (
        "Gate (FACT): 9:636F-9:6382 looks it up only with R59 bit 3 clear and the scaled vehicle speed 0x102D above 1:4FCD (0x25), or with 1:4FCC nonzero (here 00) and R80 bit 2. Here 0x102D is 0 on every pass: it is the high byte of 4 x vehicle speed 0x118E x the scale 0x12A0, and the scale's writers 8:BF5F and 8:C17C sit behind 1:52F4 = 00 (8:CA47).",
        "Electronic automatic transmission, above a low road speed" + OFF,
    ),
}

RUNS = "Runs on every pass of task 81 (FACT: 3426 passes in the R1 segments, tools/probes)."


def spec(name, x, gate, role, run=None):
    return {"name": name, "x": x, "gate": gate, "role": role, "run": run}


SPEED = "Scaled vehicle speed"
RATIO = "Learned torque ratio"
S = {}
# ---- line pressure 8:A499 and its callees ---------------------------------------------------
S["5ca0"] = spec("Line pressure: command vs TP, park, neutral and reverse", None, None,
    "8:AA01 (selector in park or neutral: bit 5 of 0x14D8): Y is the pressure command, clamped at 8:A4F8-8:A613 and stored in 0x12E4, then filtered into 0x10F4 (8:A617-8:A636). The second site 0:A4E8 (reverse engaged, bit 6) is behind the park/neutral gate 8:A49E. Nothing that runs here reads 0x12E4 or 0x10F4: the output stage 8:AC03 is behind 1:36F3 > 3 (8:ABF9).",
    run="8:AA01 runs on every pass of task 81 (FACT, 3426 passes); 0:A4E8 never (the park/neutral branch is always taken).")
S["5c90"] = spec("Line pressure: command vs TP, forward ranges", None, "pn", "0:A4F3 (routine 0:A2D1, selector in a forward range): Y is the least pressure command, taken when above the engagement value R3E (0:A4FC-0:A501).")
S["5d38"] = spec("Line pressure: engagement value vs fluid temperature, modes 2 and 3", None, "pn", "0:A35B (routine 0:A2D1): while the engagement timers 0x16F8 and 0x16F6 run, Y is the engagement pressure R3E for engagement mode 0x14DA = 2 or 3.")
S["5ef0"] = spec("Line pressure: engagement value vs fluid temperature, modes 0 and 1", None, "pn", "0:A366 (routine 0:A2D1): as 1:5D38 for engagement mode 0x14DA = 0 or 1.")
S["5d54"] = spec("Line pressure: engagement value vs engine speed at engagement", "Engine speed at engagement", "pn", "0:A45E (routine 0:A2D1): Y is the engagement pressure R3E while the first engagement timer 0x16F6 runs; X is the engine speed captured into 0x1288 at the engagement (0:A1F3).")
S["5dc4"] = spec("Line pressure: engagement ramp start vs engine speed at engagement", "Engine speed at engagement", "pn", "0:A476 (routine 0:A2D1): Y is the start word R42 of the engagement ramp, interpolated to the end word over the timer 0x16F8 (0:A492-0:A4D0).")
S["5e34"] = spec("Line pressure: engagement ramp end vs engine speed at engagement", "Engine speed at engagement", "pn", "0:A48D (routine 0:A2D1): Y is the end word R3C of the engagement ramp (0:A492-0:A4D0).")
S["5da8"] = spec("Line pressure: engagement ramp start vs engine speed, modes 2 and 3", None, "pn", "0:A393 (routine 0:A2D1): Y is the start word R42 of the engagement ramp when the first engagement timer 0x16F6 has run out.")
S["5e18"] = spec("Line pressure: engagement ramp end vs engine speed, modes 2 and 3", None, "pn", "0:A39F (routine 0:A2D1): Y is the end word R3C of the engagement ramp.")
S["5f0c"] = spec("Line pressure: engagement ramp start vs engine speed, modes 0 and 1", None, "pn", "0:A3AF (routine 0:A2D1): as 1:5DA8 for engagement mode 0 or 1.")
S["5f28"] = spec("Line pressure: engagement ramp end vs engine speed, modes 0 and 1", None, "pn", "0:A3BB (routine 0:A2D1): as 1:5E18 for engagement mode 0 or 1.")
S["5c54"] = spec("Line pressure: command vs scaled vehicle speed", SPEED, "pn", "0:A13D (routine 0:A11B, from 8:A4DB: R87 bit 1, no shift in progress): Y is the pressure command; in gear code 2 it is blended over the timer 0x16F4 (0:A142-0:A185).")
S["5aa2"] = spec("Line pressure: fluid-temperature multiplier during a shift", None, "pending", "8:A569 (register entry, member chosen by the offset words 1:7C54-1:7C5C from the desired-gear bits): the pressure command R24 x Y x 2 (8:A56C-8:A57C).")
S["5b92"] = spec("Line pressure: fluid-temperature adder during a shift", None, "pending", "8:A54B (R82 bit 5, desired-gear bits 2 without 1): Y is the signed adder R47 to the multiplied pressure command (8:A583-8:A59A).")
S["5cf8"] = spec("Pressure output: fluid-temperature multiplier", None, "ctl", "8:AC26: the filtered pressure command 0x10F4 x Y / 128 gives the input of 1:5CE0.")
S["5ce0"] = spec("Pressure output: output byte vs compensated pressure command", "Compensated pressure command", "ctl", "8:AC3E: Y, plus the adder 1:4AF4, is the output byte 0x12E1, written to device register 0x0F63 at 8:AC65. That register is the line-pressure (EPC) output in the related strategy traced in boards/eec-v/fte1-transmission-v4r.md section 1 (INFERENCE for this board: same register address; its pin is UNKNOWN).")
S["4af4"] = spec("Pressure output: fluid-temperature adder", None, "ctl", "8:AC48: Y (signed) is added to the output byte before it is stored in 0x12E1 (8:AC4F-8:AC5E).")
S["5e88"] = spec("Second duty output: adder vs fluid temperature", None, "dutyb", "0:A667: Y + byte 0x12D9, clipped to 0-255, is the duty byte 0x12C8, written to device register 0x0F6F at 0:A6B5. Which solenoid 0x0F6F drives is UNKNOWN (hardware).")
# ---- 8:A63F shift pressure adder ------------------------------------------------------------
A63F = "8:A63F is called only from 8:AB84 in the torque-based pressure routine 8:AA15, which 8:A4E3 reaches only out of park and neutral. "
S["5a96"] = spec("Shift pressure: correction vs learned torque ratio", RATIO, "pn", A63F + "8:A640: Y to byte 0x105C, which scales the throttle adders of the set 1:5F44 (8:A894-8:A8A2).")
S["7570"] = spec("Shift pressure: fluid-temperature multiplier of the phase times", None, "pn", A63F + "8:A695 and 8:A7C6 (register entry): Y is the multiplier R2C of the start-phase time 0x1050 and of the word 0x1052.")
S["7638"] = spec("Shift pressure: start-phase time vs TP", None, "pn", A63F + "8:A7DB: Y x the fluid-temperature multiplier / 128 is the start-phase time 0x1050, against which the shift timer 0x16CC is tested at 8:A92F.")
S["74d6"] = spec("Shift pressure: TP to column of the base adder tables", None, "pn", A63F + "8:A780: Y is the column of the table set 1:7180.")
S["743c"] = spec("Shift pressure: scaled vehicle speed to row of the base adder tables", SPEED, "pn", A63F + "8:A793: Y is the row of the table set 1:7180.")
S["7180"] = spec("Shift pressure: base adder vs TP and scaled vehicle speed", None, "pn", A63F + "8:A7A6: the signed cell is the base of the pressure adder R44, stored in 0x12E3 at 8:A9F1 and added twice to the torque-based pressure at 8:AB87-8:AB92.")
S["7710"] = spec("Shift pressure: end-phase adder vs scaled vehicle speed", SPEED, "pn", A63F + "8:A824: Y to byte 0x12E5, the adder of the phase after the start-phase time (8:A9C0-8:A9E4).")
S["7764"] = spec("Shift pressure: end-phase adder vs scaled vehicle speed, shift in progress", SPEED, "pn", A63F + "8:A6E3 (R85 bit 4 without bit 1): Y to byte 0x12E5.")
S["76e0"] = spec("Shift pressure: adder vs scaled vehicle speed, shift in progress", SPEED, "pn", A63F + "8:A6FD (R85 bit 4 without bit 1): Y is the pressure adder R44.")
S["5f44"] = spec("Shift pressure: throttle adder scaled by the torque-ratio correction", None, "pn", A63F + "8:A88E: Y (signed) x byte 0x105C / 128 is added to the pressure adder R44.")
S["6182"] = spec("Shift pressure: throttle adder scaled by the throttle-rate factor", None, "pn", A63F + "8:A8B1 (and 8:A88E for the members at 1:6182, 1:61A6 and 1:61B8): Y (signed) x the throttle-rate factor 0x12DA / 256 is added to the pressure adder R44.")
S["7618"] = spec("Shift pressure: adder vs scaled vehicle speed, into third from first", SPEED, "pn", A63F + "8:A910 through 8:A8E5: Y is added to the pressure adder R44 when the desired gear is third and the shift started from first gear (8:A8D2-8:A8E5).")
S["7628"] = spec("Shift pressure: adder vs scaled vehicle speed, into fourth from second", SPEED, "pn", A63F + "8:A910 through 8:A904: Y is added to the pressure adder R44 when the desired gear is fourth and the shift started from second gear (8:A8EC-8:A904).")
# ---- 8:A1FE second duty --------------------------------------------------------------------
A1FE = "Routine 8:A1FE builds byte 0x12D9 (8:A404-8:A406), the base of the second duty output (0:A667). "
S["5fa1"] = spec("Second duty output: second axis point vs scaled vehicle speed, first set", SPEED, "sol", A1FE + "8:A2A5: Y to byte 0x12D8, one of the two axis points of the interpolation at 8:A410-8:A48F.")
S["5fb1"] = spec("Second duty output: second axis point vs scaled vehicle speed, second set", SPEED, "sol", A1FE + "8:A304: Y to byte 0x12D8.")
S["60c1"] = spec("Second duty output: first axis point vs scaled vehicle speed, first set", SPEED, "sol", A1FE + "8:A2BD: Y to byte 0x12D7, the other axis point of the interpolation at 8:A410-8:A48F.")
S["60d1"] = spec("Second duty output: first axis point vs scaled vehicle speed, second set", SPEED, "sol", A1FE + "8:A31C: Y to byte 0x12D7.")
for a, site in (("5fc1", "8:A3AF"), ("6001", "8:A3EC"), ("6041", "8:A393"), ("6081", "8:A3D0")):
    S[a] = spec("Second duty output: duty vs TP and scaled vehicle speed", None, "sol", A1FE + site + ": the cell is one of the two duty values the routine interpolates between.")
# ---- shift schedule 9:60D9 ------------------------------------------------------------------
UP = {"5716": ("first to second", "0x169A", "9:61C1", "1:7024"), "572a": ("second to third", "0x169B", "9:61F3", "1:7088"), "573e": ("third to fourth", "0x169C", "9:6225", "1:70EC")}
DN = {"5752": ("second to first", "0x1694", "9:625A"), "5766": ("third to second", "0x1695", "9:6285"), "577a": ("fourth to third", "0x1696", "9:62B0")}
SCHED = " The desired-gear logic that compares it (8:980D-8:9879) is reached only through 8:9660, with the selector one-hot 0x150E in a drive range or neutral (8:964E-8:965D); here the one-hot is bit 7 (park) on every pass, so nothing reads the point."
SRUN = "Looked up on the passes where R7D bit 6 is clear and byte 0x102A is 0 (FACT: 2234 of 3426 passes in the R1 segments)."
for a, (g, ram, site, tab) in UP.items():
    S[a] = spec(f"Shift schedule: upshift speed vs TP, {g}", None, None, f"{site}: Y + the adder {tab}, corrected at 9:630C, is the {g} upshift point {ram} (8:981E-8:9842 raise the desired gear when the predicted speed byte 0x102E is above it; the fallback branch 9:6162 sets it to 0xFF)." + SCHED, run=SRUN)
for a, (g, ram, site) in DN.items():
    S[a] = spec(f"Shift schedule: downshift speed vs TP, {g}", None, None, f"{site}: Y, corrected at 9:630C, is the {g} downshift point {ram} (8:984E-8:9879 lower the desired gear when the speed byte 0x102C is below it; the fallback branch 9:6171 sets it to 0)." + SCHED, run=SRUN)
for a, (ram, site) in {"569e": ("0x169A", "9:61A9"), "56b2": ("0x169B", "9:61DB"), "56c6": ("0x169C", "9:620D"), "56da": ("0x1694", "9:6242"), "56ee": ("0x1695", "9:626D"), "5702": ("0x1696", "9:6298")}.items():
    S[a] = spec("Shift schedule: speed-point adder vs TP, scaled by the torque-ratio correction", None, None, f"{site}: Y (signed) x the correction byte 0x1054 / 32 is added to the shift point {ram} (9:630C-9:6331)." + SCHED, run=SRUN)
for a, (ram, site) in {"6200": ("0x169A", "9:61B5"), "6228": ("0x169B", "9:61E7"), "6250": ("0x169C", "9:6219"), "6214": ("0x1694", "9:624E"), "623c": ("0x1695", "9:6279"), "6264": ("0x1696", "9:62A4")}.items():
    S[a] = spec("Shift schedule: speed-point adder vs TP, scaled by the throttle-rate factor", None, None, f"{site}: Y x the throttle-rate factor (byte 0x12DB for the upshift points, 0x12DA for the downshift points) / 128 is added to the shift point {ram} (9:6317-9:6320)." + SCHED, run=SRUN)
for a, (g, ram, site) in {"7024": ("first to second", "0x1697", "9:6122"), "7088": ("second to third", "0x1698", "9:6139"), "70ec": ("third to fourth", "0x1699", "9:6150")}.items():
    S[a] = spec(f"Shift schedule: upshift speed adder vs TP and acceleration index, {g}", None, None, f"{site}: the cell to byte {ram}, added to the {g} upshift speed at 9:61CA-9:622E. Column from 1:6EFC of TP; row from 1:6EEC of the acceleration index 0x1693 (9:6051)." + SCHED, run=RUNS)
    S[a]["uw"] = "Every pass. The shift schedule that uses it needs an electronic automatic transmission" + OFF
S["57c2"] = spec("Shift schedule: engine-speed upshift limit vs TP, fallback branch", None, None, "9:617D: Y to the three engine-speed upshift limits 0x1684, 0x1686 and 0x1688 (compared with the anticipated engine speed 0x1292 at 8:97D6-8:9800), in the branch that also sets the speed points to never shift (9:6162-9:6179)." + SCHED, run="Looked up on the passes where R7D bit 6 is set or byte 0x102A is nonzero (FACT: 1192 of 3426 passes in the R1 segments).")
S["57ae"] = spec("Shift schedule: engine-speed downshift limit vs TP, fallback branch", None, None, "9:6192: Y to the three engine-speed downshift limits 0x168A, 0x168C and 0x168E (compared with the engine speed 0x1290 at 8:9884-8:98B3)." + SCHED, run="Looked up on the passes where R7D bit 6 is set or byte 0x102A is nonzero (FACT: 1192 of 3426 passes in the R1 segments).")
S["57de"] = spec("Shift schedule: third-to-fourth upshift speed adder vs TP", None, "r59", "9:60E4: Y to R30, added to the third-to-fourth upshift point 0x169C at 9:6235.")
S["57f2"] = spec("Shift schedule: fourth-to-third downshift speed adder vs TP", None, "r59", "9:60F0: Y to R32, added to the fourth-to-third downshift point 0x1696 at 9:62B9.")
S["62b0"] = spec("Shift schedule: throttle-rate factor vs TP and TP rate, first set", None, "tprate", "9:63AF (R56 bit 4 set): the cell raises or decays the throttle-rate factor 0x12DA (9:63B4-9:63ED); 0x12DB is the same, not below byte 0x13E1.")
S["62f0"] = spec("Shift schedule: throttle-rate factor vs TP and TP rate, second set", None, "tprate", "9:63AF (R56 bit 4 clear): as 1:62B0.")
# ---- 9:5FDD acceleration model ---------------------------------------------------------------
S["6f38"] = spec("Shift schedule: road-load term vs vehicle speed", "Vehicle speed, high byte", None, "9:5FFC: Y is subtracted from the drive term (torque byte 0x07C1 x the gear ratio word 0x129C x 1:5272 x the speed scale 0x12A0); the difference is byte 0x1692 and the input of 1:6EC4 and 1:6F10. Here the speed scale 0x12A0 is 0 (its writers are behind 1:52F4 = 00 at 8:CA47), so the drive term is 0 on every pass. No reader of 0x1692 was found.", run=RUNS + " Skipped while a shift is in progress (R85 bit 7, 9:5FDE).")
S["6ec4"] = spec("Shift schedule: acceleration at the low reference vs net drive term", "Net drive term", None, "9:6018: Y (signed) is the lower of two reference accelerations; the acceleration index 0x1693 = 256 x (acceleration word 0x1022 - Y) / (1:6F10 - Y), clipped to 0-255 (9:602D-9:6051). The index is the row input of the tables 1:7024, 1:7088 and 1:70EC.", run=RUNS)
S["6f10"] = spec("Shift schedule: acceleration at the high reference vs net drive term", "Net drive term", None, "9:6024: Y (signed) is the upper reference acceleration of the index 0x1693 (see 1:6EC4).", run=RUNS)
S["6f5c"] = spec("Shift schedule: least acceleration for the second-to-third upshift", None, None, "9:6093 (1:5271 nonzero, selector code unchanged): the signed cell x the speed scale 0x12A0 / 512 is compared with the acceleration word 0x1022 (zeroed with the vehicle speed at 8:3C69); when that word is at or below it, bit 3 of 0x15C6 is cleared (9:60A3-9:60A9), and 8:982C allows the second-to-third upshift only with the bit set." + SCHED, run=RUNS)
S["6f5c"]["uw"] = "Every pass. The shift schedule that uses it needs an electronic automatic transmission" + OFF
S["6fc0"] = spec("Shift schedule: least acceleration for the third-to-fourth upshift", None, None, "9:60BA: as 1:6F5C for bit 2 of 0x15C6, which 8:9818 tests for the third-to-fourth upshift." + SCHED, run=RUNS)
S["6fc0"]["uw"] = S["6f5c"]["uw"]
# ---- 8:4189 learned torque ratio ---------------------------------------------------------------
S["55aa"] = spec("Expected torque byte vs engine speed and TP", None, None, "8:41EC: the cell to byte 0x1059; the torque byte 0x12DF x 128 / cell is the instant ratio 0x1056, which is rate-limited (0x1057, 0x1058) and filtered into the learned ratio 0x1055 (8:41FB-8:4293), kept in 0x089C. Column from 1:5572 of the engine speed 0x1290, row from 1:5546 of filtered TP. Readers of 0x1055: 1:559E here and 1:5A96 (8:A640, not reached).", run="Runs once the hold byte 0x1779 has run down to 0; 8:41B5-8:41C5 reloads it from 1:4F76 unless filtered TP is at or above 1:4F74 and engine speed at or above 1:4F72. FACT: 425 of 3426 passes in the R1 segments.")
S["55aa"]["uw"] = "Sustained high throttle and engine speed. Its result is used only by the automatic shift schedule"
S["559e"] = spec("Shift-point correction vs learned torque ratio", RATIO, None, "8:4297: Y (signed) to byte 0x1054, the correction that scales the speed-point adders 1:569E-1:5702 (9:630C) and the engine-speed limits (9:62D1). Those feed only the shift schedule, which nothing reads here.", run="Runs with table 1:55AA (8:41B5-8:41CE). FACT: 425 of 3426 passes in the R1 segments.")
# ---- 8:9516 ----------------------------------------------------------------------------------
for a, (site, reg, cond) in {"7150": ("8:951F", "R26", "desired gear code 4"), "7168": ("8:9529", "R27", "desired gear code 6 from gear code 2"), "7174": ("8:9533", "R28", "desired gear code 6 from gear code 4"), "715c": ("8:953D", "R29", "desired gear code 8")}.items():
    S[a] = spec("Engine-speed to road-speed ratio limit vs scaled vehicle speed", SPEED, None, f"{site}: Y to {reg}, compared with the ratio byte 0x100F (engine speed / 2 / vehicle speed byte 0x1019, 9:6727-9:6739) for {cond} (8:957B-8:95AA); the test sets or clears R67 bit 0. The compare is reached only with the selector code 0x06FD at 8 or below (8:9569-8:956C); here it is 0x0E on every pass, so Y is computed and dropped.", run=RUNS)
# ---- 8:9634 / 8:9C1A / 8:9CEB ----------------------------------------------------------------
S["53de"] = spec("Shift schedule: hold time vs scaled vehicle speed, manual range from fourth gear", SPEED, "man12", "8:969A: Y to the timer word 0x1706.")
S["53f6"] = spec("Shift schedule: upshift hold time vs scaled vehicle speed", SPEED, "sched", "8:9CBC (routine 8:9C1A, the upshift step): Y to the timer word 0x1706.")
S["5626"] = spec("Shift schedule: engine-speed limit of a downshift vs scaled vehicle speed", SPEED, "sched", "8:9D9E (routine 8:9CEB, the downshift step; register entry, member by target gear): Y, less the offset 1:5686, is compared with the engine speed 0x1290.")
S["5686"] = spec("Shift schedule: engine-speed offset of a downshift vs fluid temperature", None, "sched", "8:9D59 (routine 8:9CEB): Y is the offset R2C taken from the limit 1:5626.")
S["60e2"] = spec("Shift schedule: downshift hold time vs scaled vehicle speed", SPEED, "sched", "8:9E25 (routine 8:9CEB; register entry, member by target gear): Y to R30, the hold time of the step.")
S["6142"] = spec("Shift schedule: downshift hold time vs scaled vehicle speed, to fourth-gear code from first or second", SPEED, "sched", "8:9DE2 (routine 8:9CEB): Y to R30.")
S["6162"] = spec("Shift schedule: downshift hold time vs scaled vehicle speed, to fourth-gear code from third", SPEED, "sched", "8:9DF6 (routine 8:9CEB, R81 bit 2): Y to R30.")
# ---- shift events 0:A92F ---------------------------------------------------------------------
EV = "The words it sets are read by the PIP handler's shift window (0:2DCC-0:2E79, R71 bits 4 and 5), which never opens here. "
S["54e2"] = spec("Upshift event: turbine-period offset vs turbine speed, into second gear", None, "shiftev", EV + "0:AA51: Y to word 0x104E, added to the turbine period captured at the shift (0:2DE3-0:2DE7).")
S["54c6"] = spec("Upshift event: turbine-period offset vs turbine speed, into third and fourth gear", None, "shiftev", EV + "0:AA8C: Y to word 0x104E.")
S["548e"] = spec("Upshift event: turbine-period margin vs the shift word, into second gear", "Shift word", "shiftev", EV + "0:AA3E (routine 0:A9D1): Y to word 0x104C, taken from the expected period 0x1048 at 0:2E19-0:2E1D. X is R42, computed at 0:AA1E-0:AA21 from the gear ratio word 0x129C.")
S["54aa"] = spec("Upshift event: turbine-period margin vs the shift word, into third and fourth gear", "Shift word", "shiftev", EV + "0:AA33 (routine 0:A9D1, gear code 6 or 8): Y to word 0x104C.")
S["543e"] = spec("Upshift event: event byte vs TP, into third gear", None, "shiftev", "0:AA9E: Y to byte 0x12EF with 1:4F60 to 0x12EE. No reader of 0x12EF was found by its direct operand forms (UNKNOWN use).")
S["544e"] = spec("Upshift event: event byte vs TP, into fourth gear", None, "shiftev", "0:AAAD: Y to byte 0x12EF with 1:4F61 to 0x12EE. No reader of 0x12EF was found by its direct operand forms (UNKNOWN use).")
S["2a20"] = spec("Upshift event: event byte vs TP and scaled vehicle speed, into second gear", None, "shiftev", "0:AA7E: the cell to byte 0x12EF with 1:4F5F to 0x12EE. No reader of 0x12EF was found by its direct operand forms (UNKNOWN use).")
S["531e"] = spec("Downshift event: TP to column of the event tables", None, "shiftev", "0:AB01 (routine 0:AAE5): Y is the column of the table set 1:2A60.")
S["534e"] = spec("Downshift event: scaled vehicle speed to row of the event tables", SPEED, "shiftev", "0:AB1A (routine 0:AAE5): Y is the row of the table set 1:2A60.")
S["2a60"] = spec("Downshift event: event byte vs TP and scaled vehicle speed", None, "shiftev", "0:AB32 (routine 0:AAE5): the cell to byte 0x12EF with the byte at 1:4F62 + gear to 0x12EE. No reader of 0x12EF was found by its direct operand forms (UNKNOWN use).")
S["535e"] = spec("Downshift event: window word vs scaled vehicle speed", SPEED, "shiftev", EV + "0:ABBB (routine 0:AB4D): Y, blended with 1:53FE, to word 0x1030, compared in the PIP handler at 0:2E62.")
S["53fe"] = spec("Downshift event: blend weight vs scaled vehicle speed", SPEED, "shiftev", EV + "0:AB62 (routine 0:AB4D): Y to R3C, the weight of the blend with the word at 1:5036 + gear (0:AB67-0:ABB3).")
# ---- engagement tables -----------------------------------------------------------------------
S["7788"] = spec("Engagement: timer vs engine speed and fluid temperature, modes 0 and 1", None, "engage", "0:A250: the cell x 32 to the engagement timer 0x16F6, and the same plus 1:65F0 to 0x16F8 (0:A255-0:A267). Column from 1:77B8 of engine speed 0x1290, row from 1:77D4 of the fluid temperature.")
S["77a0"] = spec("Engagement: timer vs engine speed and fluid temperature, modes 2 and 3", None, "engage", "0:A250: as 1:7788 with the offset 1:65F2, for engagement mode 0x14DA = 2 or 3.")
# ---- TFT at start, TCC -----------------------------------------------------------------------
S["552e"] = spec("Fluid temperature at start to the warm limit", None, "tftstart", "0:AEED: fluid temperature at or above Y, or the timer 0x17A4 at or above 1:4F9A, sets R63 bit 0; until then 1:4F96 replaces 0x80 in byte 0x12C9 (0:AEF6-0:AF11). 0x12C9 scales the shift points at 9:6334.")
S["54fe"] = spec("Fluid temperature at start to the rise limit", None, "tftstart", "0:AF1D: fluid temperature at or above Y with coolant at or above 1:4F5B sets R91 bit 6 (0:AF26-0:AF31).")
S["5c3c"] = spec("Fluid temperature at start to the cold limit", None, None, "8:B981: Y above the fluid temperature 0x12B0, with the timer 0x17A4 below 1:50BA, sets R6D bit 0 (8:B988-8:B999), read at 8:9EC2 (not reached). Here both sides are constants: the start sum 0x1280 stays 0 and 0x12B0 keeps its power-up value 0x01E0, because the fluid-temperature read 8:C71B is called only when 1:36F3 is 4 or more (8:CA73-8:CA7C). 8:B98C always jumps, so the bit is never set.", run=RUNS)
S["587e"] = spec("Converter clutch: slip-control word vs fluid temperature", None, "tccduty", "0:B177 (routine 0:B163, register entry; two members per pass, blended at 0:B25A-0:B26A): the result to word 0x1270.")
S["560e"] = spec("Shift schedule: fluid-temperature multiplier of the look-ahead time", None, None, "0:B320 (called at 0:B2A0 for the upshift look-ahead; the downshift call 0:B318 is skipped in gear code 2): Y x the byte at 1:4FC0 + gear, plus 1:4FD6 or 1:4FDE and the word 0x0366, is a time; time x acceleration 0x1024 is added to the vehicle speed 0x118E and scaled by 0x12A0 into the predicted speed byte 0x102E (0:B329-0:B38E, 0:B2A2). Its one reader, 8:9811, is in the shift schedule (not reached). Here X is the constant 0x01E0 and the scale 0x12A0 is 0, so 0x102E is 0.", run=RUNS)
# ---- TCC schedule 8:AEA2 ---------------------------------------------------------------------
TCC = "Routine 8:AEA2 sets (8:AF34) or clears (8:AF2F) the converter-clutch request R62 bit 3 from three byte functions of TP handed to 8:AF6B in R36, R40 and R42; the member is the gear code (4, 6, 8). "
for a, (t, site, reg) in {
    "58fe": ("apply test, main curve", "8:AF04", "R36"),
    "593a": ("apply test, main curve, hot state", "8:AF04", "R36 when R80 bit 2 is set (8:AE6F-8:AE9E: coolant or fluid temperature above its limit)"),
    "5976": ("apply test, second curve", "8:AF04", "R40"),
    "5842": ("apply test, third curve", "8:AF04", "R42"),
    "59b2": ("release test, main curve", "8:AF2B", "R36"),
    "59ee": ("release test, main curve, hot state", "8:AF2B", "R36 when R80 bit 2 is set"),
    "5a2a": ("release test, second curve", "8:AF2B", "R40"),
    "5806": ("release test, third curve", "8:AF2B", "R42"),
}.items():
    S[a] = spec(f"Converter clutch schedule: {t} vs TP", None, "tcc", TCC + f"{site}: the function in {reg}. What 8:AF6B compares each curve with was not followed further (r2-transmission.md, Still open).")
# ---- outside task 81 -------------------------------------------------------------------------
S["7960"] = spec("Out-of-gear window vs filtered torque-model word", "Filtered torque-model word", None,
    "9:7603 (task 39, routine 9:75DD): Y to byte 0x03CA, the length of the window in counts of the timer 0x175F that 9:667B restarts when the in-gear flag R73 bit 4 changes; inside the window, out of gear, 9:7636-9:765F sets Rc3 bit 4 and the byte 0x06D0. The block runs for a manual gearbox: 9:75E4-9:75EB skips it when the gearbox byte 1:36F4 is above 3 (here 02, so it is not skipped; FACT, 2319 passes reach 9:75ED). It also needs the in-gear flag R73 bit 4 clear (9:75E1), bit 4 of 0x03AB clear and bit 2 of 0x06D8 set (engine speed more than 1:348C above the idle target, 9:7319-9:7339). X is 0x079E, a filtered copy (8:27A4 at 9:22BC) of a word of the routine at 9:2289-9:22C1; which quantity it is was not followed here.",
    run="Not reached in the R1 segments: bit 2 of 0x06D8 and a clear in-gear flag never coincided (9:75F4 always jumped). The in-gear flag follows the A/D word 0x0368 against 1:5216 above 1:4838 rpm (9:6652-9:6660), and the plant never took that input below the threshold.")
S["391a"] = spec("Idle air: term vs latched RPM above target idle", None, None,
    "Two sites. 9:2303 (closed throttle, Rca bit 7): Y + 1:6432 at or above the idle-air word 0x026E sets Rc3 bit 6 (9:230C-9:231B), read at 9:23A5. 8:69EC: Y is the idle-air term R3E, x 1:4898 / 32768 unless R56 bit 6 is set (8:69F3-8:6A05). X is the latched engine speed 0x0280 (8:6772) less the idle target byte 0x118D x 64.",
    run="9:2303 runs at closed throttle (FACT: 2852 of 3426 passes). 8:69EC needs R69 bit 4, set at 8:6736-8:6745 when the vehicle speed byte 0x1019 reaches 1:2399 + 1:239A; in the R1 segments it never did, because the vehicle speed word 0x118E was zeroed at 8:3C55 on 3421 of 3427 passes (the vehicle-speed input barely reaches the code; r2-transmission.md, Still open).")
for a, (site, w, sink) in {"47b0": ("0:8CB6", "0x1654", "0x1656"), "47ce": ("0:8CD5", "0x1653", "0x1658"), "47ec": ("0:8CF4", "0x1654", "0x165A")}.items():
    S[a] = spec(None, None, None,
        f"{site} (task 60): the cell x the weight {w} / 4, capped at 0x0F00, to word {sink}. The weights are written by task 54 (8:E98F-8:EA6D) from the state byte 0x15C0: state 2 gives 0x80 for both, states 3 and 4 the bytes 1:235C and 1:235D, any other state the ramps 1:239C / 1:23E0 or 1:23B0 / 1:23F8 over the timer 0x16C4, and 0 in state 1 or when bit 7 of 0x0A42 or 0x0A44 is set. 0x15C0 is written at 8:ECDF, inside the intake-runner monitor (8:EC77-8:EFE0), so the weights follow the runner state (INFERENCE: the writer's place; the monitor's own trace would confirm it). Nothing here belongs to the gearbox.",
        run="Runs on every pass of task 60 (FACT, 3426 passes).")
    S[a]["uw"] = "Every pass, weighted by the intake-runner state"

BANNED = ["—", "–", "…", "...", "(s)", "docs/", ".md", "Cmd-", "(Cmd", "A/F"]
BANNED_WORDS = ["yet", "todo", "planned", "not supported", "not known", "assumed", "research", "engine simulator", "module"]


def lint(text):
    """The UI copy lint's findings for a name, x_name or used_when (copy_lint.rs raw_identifiers)."""
    bad = [b for b in BANNED + ["0x", "[", "]", "table.", "axis.", "function.", "ram.", "scalar.", "flag."] if b in text]
    low = text.lower()
    bad += [w for w in BANNED_WORDS if re.search(r"(?<![0-9a-z_])" + re.escape(w) + r"(?![0-9a-z_])", low)]
    for word in re.split(r"[^0-9A-Za-z._]+", text):
        word = word.rstrip(".")
        if len(word) == 4 and re.fullmatch(r"[0-9A-Fa-f]{4}", word) and re.search(r"\d", word) and re.search(r"[A-Fa-f]", word):
            bad.append(word)
        if re.fullmatch(r"R[0-9A-Fa-f]{1,2}\.[0-7]", word) or re.fullmatch(r"fn[0-9A-F]{4}", word):
            bad.append(word)
    return bad


SUFFIX = re.compile(r", (gear code .*|mode index .*|target gear code .*|offset word .*|index \d.*|mode \d.*)$")


def set_field(block, key, value):
    pat = re.compile(r"^(" + key + r"\s*=\s*)\"[^\"]*\"", re.M)
    assert pat.search(block), key
    return pat.sub(lambda m: m.group(1) + '"' + value.replace("\\", "\\\\") + '"', block, count=1)


def get(block, key):
    m = re.search(r"^" + key + r'\s*=\s*"([^"]*)"', block, re.M)
    return m.group(1) if m else None


def set_label(block, key, label):
    m = re.search(r"^field_labels\s*=\s*\{(.*)\}", block, re.M)
    if not m:
        return block
    items = [i.strip() for i in m.group(1).split(",") if i.strip()]
    items = [i for i in items if not i.startswith(key + " ")]
    items.append(f'{key} = "{label}"')
    return block[: m.start()] + "field_labels = { " + ", ".join(items) + " }" + block[m.end() :]


def clean_old(note):
    note = re.sub(r"\s*Role: not traced yet\.?", "", note)
    note = re.sub(r"\s*Role not traced yet:[^.]*\.", "", note)
    note = re.sub(r"\s*\[role not traced yet\]", "", note)
    note = re.sub(r"\s*The census name '[^']*'\.?", "", note)
    kept = [x for x in re.split(r"(?<=\.) ", note) if not re.search(r"not traced|untraced|role is not", x, re.I)]
    return " ".join(kept).strip()


def main():
    path, census = sys.argv[1], sys.argv[2]
    check = "--check" in sys.argv
    text = open(path, encoding="utf-8").read()
    by_entry = {}
    for r in csv.DictReader(open(census, encoding="utf-8"), delimiter="\t"):
        for e in r["entry"].replace(";", ",").split(","):
            if e.strip():
                by_entry[e.strip()] = r["addr"].split(":")[1]
    by_entry["function.t39_fn_7960"] = "7960"
    parts = re.split(r"(\n(?=\[))", text)
    changed, problems, seen = 0, [], set()
    for i, block in enumerate(parts):
        m = re.match(r"\[((?:table|function)\.[^\]]+)\]", block)
        if not m or m.group(1) not in by_entry or by_entry[m.group(1)] not in S:
            continue
        if NOTE in (get(block, "src") or ""):
            continue
        kind = m.group(1).split(".")[0]
        row = by_entry[m.group(1)]
        sp = S[row]
        seen.add(row)
        old_name, old_note = get(block, "name"), get(block, "note") or ""
        new = block
        if sp["name"]:
            suf = SUFFIX.search(old_name)
            cn = re.search(r"census name '[^']*?, ((?:gear code|mode index|target gear code|offset word|index \d|mode \d)[^']*)'", old_note)
            suffix = ", " + (suf.group(1) if suf else cn.group(1)) if (suf or cn) else ""
            suffix = re.sub(r" \(1:[0-9A-Fa-f]{4}\)", "", suffix)
            new = set_field(new, "name", sp["name"] + suffix)
        if sp["x"] and kind == "function":
            new = set_field(new, "x_name", sp["x"])
            new = set_label(new, "x_name", "INFERENCE")
        gate_note, gate_uw = GATES[sp["gate"]] if sp["gate"] else ("", "")
        run = sp["run"] or ("Not reached on this calibration." if sp["gate"] else "")
        note = " ".join(x for x in (sp["role"], gate_note, run) if x)
        old = clean_old(old_note)
        if row == "7960":
            old = ""
        if old:
            note += " Layout and site as first read (static trace): " + old
        assert '"' not in note, m.group(1)
        new = set_field(new, "note", note)
        sect = "section 5" if row in ("7960", "391a", "47b0", "47ce", "47ec") else ("section 3" if sp["gate"] else "section 4")
        new = set_field(new, "src", get(block, "src") + f"; {NOTE} {sect}")
        if kind == "table":
            uw = sp.get("uw") or gate_uw
            if uw:
                new = set_field(new, "used_when", uw)
                new = set_label(new, "used_when", "FACT")
        for key in ("name", "x_name", "used_when"):
            v = get(new, key)
            if v and lint(v):
                problems.append(f"{m.group(1)} {key}: {lint(v)} in {v!r}")
        if new != block:
            changed += 1
            parts[i] = new
    missing = set(S) - seen
    print(f"{changed} entries changed; spec rows without an entry to change: {sorted(missing)}")
    for p in problems:
        print("LINT", p)
    if problems:
        sys.exit(1)
    if not check:
        open(path, "w", encoding="utf-8").write("".join(parts))


main()
