#!/usr/bin/env python3
"""The [catalogue] emulator_support text of the two BOA ledgers, after the complete definition.

usage: catalogue_text.py GTAS4_LEDGER BABY_LEDGER
"""
import re
import sys

TEXT = {
    'GTAS4': ("verified ledger, complete to agent-tools.md section 6 (research/05-hardware-io/boa-definition/COMPLETE.md): "
              "every lookup, scalar and flag its code reads defined and traced (no lookup undefined after the census and "
              "every routine, every calibration read inside an entry, no read heat left outside the ROM checksum), ported "
              "from ANY1 (58665f2f) and then traced code area by code area; cal, labels, key cycle with KAM 0x0700-0x07FF, "
              "self-test (KOEO on the bench and the car, the kickdown prompt answered; KOER), stored codes (obd), wire faults "
              "on every external analogue input with the code each sets, the DCL link at 19200 (handshake, PIDs, codes, "
              "KOEO and KOER over DCL, the scan tool), the dashboard, bench, engine and phase; on its own engine, the BOA, "
              "with the A4LD automatic, it starts, idles at about 720 rpm, closes the loop, shifts 3-4 and locks the "
              "converter. Open items are listed in COMPLETE.md section 6"),
    '7af4e252': ("verified ledger, complete to agent-tools.md section 6 (research/05-hardware-io/boa-definition/COMPLETE.md): "
                 "GTAS4's entries ported by matching code and placed on BABY's own bytes, and BABY's additions (the latched "
                 "alternate mode, the open-loop lambda floor) traced; cal, labels, key cycle with KAM 0x0700-0x07FF, "
                 "self-test (KOEO with the kickdown prompt answered; KOER), stored codes (obd), wire faults on every external "
                 "analogue input, the DCL link at 19200, the dashboard, bench, engine and phase; on the BOA with the A4LD "
                 "it starts, idles, closes the loop and shifts as 1GAA. Open items are listed in COMPLETE.md section 6"),
}
for p, key in zip(sys.argv[1:3], ('GTAS4', '7af4e252')):
    s = open(p).read()
    s, n = re.subn(r'^(emulator_support = \{ v = ")[^"]*(")', lambda m: m.group(1) + TEXT[key] + m.group(2), s, count=1, flags=re.M)
    open(p, 'w').write(s)
    print(p, n)
