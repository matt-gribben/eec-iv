# Sources — 11-j3-interface

Grades: **A** = Ford primary / manufacturer datasheet. **B** = well-established secondary or working design. **C** = forum / single report.

| # | Source | Grade | Location | Used for |
|---|---|---|---|---|
| S1 | Ford *EEC-IV Custom Integrated Circuits Architecture and Hardware Reference*: §5-2, 5-4.2, 5-10 (p.5-65), ch.8 §8-2, ch.10 Tables 10-1/2/3, §10-11, App. A-2…A-5 | A | `../10-sources/EEC-IV-Custom-ICs-Architecture-Hardware-Reference.pdf`. Origin https://github.com/OpenEEC-Project/Useful-Docs | Protocol, modes, dump procedure, DC levels, EPROM pinout |
| S2 | Ford *EEC-IV Calibration Console and DAC Module Course Text* (1988) | A | `../10-sources/EEC-IV_CalibrationConsole_DAC_CourseText_1988.pdf` | Remote Box / J3 edgecard (XF-251351-C) |
| S3 | Tom Cloud, *Technical Notes on the EEC-IV MCU* (eectch98 / eectec10) | B | `../10-sources/`; https://www.auto-diagnostics.info/pdf/ford_eectch98.pdf | J3 Table 15, MBus control table, dump anecdotes |
| S4 | Andrew March, EECSucka / Son of EECSucka / J3 adaptor / J3 simulator pages, schematics, source, captures (1998–2000) | B | https://github.com/OpenEEC-Project/EECSucka-Archive; copies in `reference/`, `captures/` | Proven dump sequences, J3 pin names (HLOS), bench power, timing captures |
| S5 | Kevin Timmermann 74HC J3 adaptor (as drawn by March) | B | `reference/march-j3-adaptor-epld.pdf` | Discrete MBus slave; 34-way connector mapping; EPR-DIS on J3-16 |
| S6 | eectuning.org t=23493, t=24188, t=13989, t=5426, t=3942, t=21399 | C | https://eectuning.org/forums/viewtopic.php?t=23493 (etc.) | Field reports: TSTSTB debate, EEC-V SCP reads, J3 cleaning and fit |
| S7 | Moates QuarterHorse / F3v2 / getting-started pages | B | https://shop.moates.net/pages/quarterhorse , https://shop.moates.net/pages/f3v2 , https://shop.moates.net/pages/ford-tuning-getting-started-with-moates-hardware | RAM shadowing, layouts, J3 cleaning, key-off rule |
| S8 | TI Performance J3 chip installation instructions | B | https://www.tiperformance.com.au/Documents/J3%20Chip%20Installation%20Instructions.pdf | Finger plating, AU Falcon J3-enable links |
| S9 | RP2350 datasheet (§11 PIO, §14.8–14.9 FT pads, Tables 1673/1680/1683) | A | https://datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf | 5 V tolerance conditions, PIO capability |
| S10 | RP2040 datasheet Table 622 | A | https://datasheets.raspberrypi.com/rp2040/rp2040-datasheet.pdf | RP2040 not 5 V tolerant |
| S11 | Raspberry Pi RP2350 A4 announcement | A | https://www.raspberrypi.com/news/rp2350-a4-rp2354-and-a-new-hacking-challenge/ | "keep IOVDD powered when 5V is applied" |
| S12 | PicoROM; One ROM; Pico2ROMEmu | B | https://github.com/wickerwaka/PicoROM , https://github.com/piersfinlayson/one-rom , https://github.com/kyo-ta04/Pico2ROMEmuBR | Precedent for RP2040/RP2350 ROM emulation latency |
| S13 | STM32F411 DS10314; STM32H743 DS12110; ST KB on FT pins | A | https://www.st.com/resource/en/datasheet/stm32f411ce.pdf ; https://community.st.com/t5/stm32-mcus/what-is-the-maximum-input-voltage-that-can-be-applied-to-my/ta-p/49613 | FT conditions |
| S14 | Espressif ESP-FAQ hardware design; Camera FAQ | A | https://docs.espressif.com/projects/esp-faq/en/latest/hardware-related/hardware-design.html | 3.6 V GPIO limit; LCD_CAM limits |
| S15 | Lattice iCE40 UltraPlus datasheet FPGA-DS-02008 | A | Lattice | SPRAM 128 KB, 3.46 V VCCIO |
| S16 | TI SN74LVC8T245, SN74LVC245A, SN74LVC4245A, TXB0108, TXS0108E, SCEA043, SN74LVC574A | A | ti.com datasheets | Translator selection and delays; why auto-direction parts fail |
| S17 | OpenEEC A9L disassembly listing | B | https://github.com/OpenEEC-Project/EEC-IV_A9L/blob/master/A9L_lst.txt | Checksum routine |
