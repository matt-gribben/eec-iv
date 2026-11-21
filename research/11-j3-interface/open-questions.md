# J3 Interface — Open Questions

Ordered by how much each one blocks the build plan in [`hardware-spec.md`](./hardware-spec.md).

| # | Question | Blocks | How to resolve |
|---|---|---|---|
| Q1 | Which CPU (8061/8065) and ROM device (8763 ×1/×2, 87C66, 87F66, 8361) does the **EMA-100** (1GAA/1GAB/BABY) use? | Dump method choice (procedures §1) | Open the module. Photograph the PCB, chip markings and J3. |
| Q2 | Is the EMA-100 J3 pinout identical to the US SD/A9L-class table? | Everything | Continuity-test J3 pins against the CPU (68-pin: MB0–7 = 61–68, STB 59, IT 58, DI 57, PAUSE 60, RESET 3) and EPROM pins (Table 10-2). |
| Q3 | Cause of the "clams up after ~300 bytes" report in TSTSTB dumps | Dump reliability | Scope PAUSE, RESET, J3-2 VCC and the 5 V supervisor during a dump. Check whether RESET pulses (watchdog/supervisor). |
| Q4 | Does the 81C61 RAM answer DAR reads with RESET low? Is KAM preserved? | RAM/KAM snapshot | Compare a passive-snoop RAM image with a PAUSE+RESET DAR-read image. |
| Q5 | Meaning of the extra 3rd STB in Son of EECSucka's SPC load | Robust §3 dump | Try the §3a (two-pulse) sequence on the bench and compare with §3b. |
| Q6 | What does J3-4 **HLOS** do when driven? | Not needed for dump; possibly useful for test | It is named HLOS (Hardware Limited Operating Strategy) in Andrew March's VFA2 capture trailer and in the Son of EECSucka schematic. Leave it unconnected. |
| Q7 | Which J3 pins reach 87F66 VPP/ERS (J3-20 PROGRAM, J3-14 ERASE)? | In-circuit flash programming (out of scope) | Continuity on an 87F66 board. The programming algorithm is in a Ford spec we don't have. **EEC-V angle:** CDAN2 shows the OEM flash path is **SCP**, not J3. A static scan of the 39 public EEC-V images found no flash erase/program routine in the strategy image (`../06-diagnostics/scp-flash/tools/README.md`), so the writer comes from the tool or from a region the `.BIN` omits; a live DMR + Download&Execute session is the way to look (`../06-diagnostics/scp-flash-and-debug.md` §6). |
| Q8 | EEC-V/8065 timing margin for an MCU-based emulator | EEC-V support | VFA2 capture shows 125 ns minimum STB spacing. Needs FPGA-class logic (hardware-spec §6). |
| Q9 | Does BOA EMA-100 have a DCL link? | Non-J3 live data | See `../06-diagnostics/open-questions.md`. |
