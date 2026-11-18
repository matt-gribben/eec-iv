# 11 — J3 Service Port Interface

## Purpose

Everything needed to build and operate a J3 interface for the Ford EEC-IV, with EEC-V notes where they differ:
- **dump** the ROM (and RAM/KAM),
- **snoop** the memory bus for live data and golden emulator traces,
- **emulate** the ROM to run modified calibrations.

Primary goal: obtain a verified **1GAA / 1GAB / BABY (EMA-100)** dump for the emulator project (`../08-emulator-notes/`, `../09-calibrations/roms/`).

## Files

| File | Contents |
|---|---|
| [mbus-protocol.md](./mbus-protocol.md) | MBus signals and memory state machine, **measured timing from real J3 captures**, CPU bus-drive modes, memory devices |
| [j3-connector-and-electrical.md](./j3-connector-and-electrical.md) | Mating connector (2×17 IDC), full pinout with directions/pull-ups, DC levels (HWREF 5-65), power, protection rules |
| [procedures.md](./procedures.md) | Step-by-step: identify ROM chip; TSTSTB dump; test-equipment dump (+ field-proven Son of EECSucka variant); RAM/KAM; verification; checksum; modification route |
| [hardware-spec.md](./hardware-spec.md) | **J3 Bridge** spec: RP2350B + SN74LVC8T245 + SN74LVC06A (inverting open-drain) + SN74LVC244A readback. Platform comparison (ESP32 / STM32 / RP2350 / iCE40), pin budget, BOM, firmware architecture (safety FSM, snoop, emulation prefetch), host protocol, test plan |
| [open-questions.md](./open-questions.md) | What still has to be measured on a real EMA-100 |
| [sources.md](./sources.md) | Bibliography for this folder |
| [captures/](./captures/) | Andrew March's SD20 (EEC-IV) and VFA2 (EEC-V) J3 logic-analyser captures + `decode_la.py` |
| [reference/](./reference/) | EECSucka v2.00 (EEC-IV) and Son of EECSucka v5.01 (EEC-V) schematics + source; Timmermann/March 74HC J3 adaptor; J3 simulator |

## Key findings (one screen)

1. **Bus:** 8 multiplexed lines + STB/IT/DI. Each memory chip keeps its own SPC/DAR. Bytes are latched or sampled on **STB↓**.
2. **Timing (measured):** the EEC-IV STB is ≥200 ns apart. Memory must drive data ≤~150 ns after STB↓ or DI↑. EEC-V is ≥125 ns.
3. **Taking the bus:**
   - PAUSE low = ROM-dump mode. The CPU holds STB/DI/IT high; clock with TSTSTB, 8762/8763 only.
   - PAUSE+RESET low = full test-equipment mastery.
   - Driving the bus in normal mode damages the CPU.
4. **The chip type matters:** on 87C66/87F66, J3-22 is TSEN (shadow memory), not a dump clock.
5. **Emulation:** EPROMDIS (J3-16) low tri-states the onboard ROM. The proven 74HC adaptor did exactly this.
6. **Hardware:** RP2350 PIO behind 5 V dual-supply translators. ESP32 is unsuitable for the bus but fine as a Wi-Fi companion.

Earlier summary note: [`../05-hardware-io/j3-service-port.md`](../05-hardware-io/j3-service-port.md).
