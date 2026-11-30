#!/usr/bin/env python3
"""Write the analogue inputs' wire-fault wiring (class, levels, expect) into a BOA ledger's [signals].

usage: wire_signals.py LEDGER.toml RUNS_PREFIX

RUNS_PREFIX is how the source texts name the runs (`runs/faults/` for 1GAA, the same runs re-taken
on BABY under `runs/faults/baby/`). Each signal line `NAME = { pin = ..., ... }` gets the keys
below appended before its closing brace (a line that already has `class =` is left alone). The
codes are FACT from the runs on the reference image (GTAS4.md section 16); the levels are the
module's input network as labelled.
"""
import re
import sys

path, runs = sys.argv[1], sys.argv[2]
TH = "research/05-hardware-io/technical-notes.md section 6.4: NTC thermistors to SIG RTN, pulled up inside the EEC toward VREF"
SG = "a signal shorted to SIG RTN is 0 V at the pin, 0 counts on a converter whose low reference is SIG RTN (faults.md section 1.1)"
SV = "faults.md section 1.1: the A/D reference is VREF, so VREF on the pin is full scale"
OPEN0 = ("the module's input bias on a non-thermistor input is UNKNOWN in the corpus (faults.md section 1.1, Q2); "
         "INFERENCE that it is low: Ford's strategy book lists the MAF's open circuit as the below-minimum code "
         "(two-digit 66, 'MAF sensor circuit open', research/10-sources/pdfs/GUFB-strategy-book.txt line 72940), "
         "the same converter input network")


def lv(v, label, src):
    return '{ v = %d, label = "%s", src = "%s" }' % (v, label, src)


def wiring(cls, cls_label, cls_src, open_, sg, sv, expect, exp_src):
    out = ', class = { v = "%s", label = "%s", src = "%s" }' % (cls, cls_label, cls_src)
    if open_:
        out += ', open = ' + lv(*open_)
    out += ', short_ground = ' + lv(*sg)
    out += ', short_vref = ' + lv(*sv)
    out += ', expect = { %s, label = "FACT", src = "%s" }' % (', '.join('%s = "%s"' % kv for kv in expect), exp_src)
    return out


def koeo(name, lo, hi):
    return "%skoeo_%s_0 and koeo_%s_1023 (KOEO on the bench with the channel at 0 and 1023 counts: %s and %s)" % (runs, name, name, lo, hi)


def cont(name, lo, hi):
    return "%srun_%s_0 and run_%s_1023 (60 s running with the channel at 0 and 1023 counts, then KOEO: the continuous codes %s and %s after the separator)" % (runs, name, name, lo, hi)


W = {
    'ect': wiring('thermistor', 'FACT', TH, (1023, 'INFERENCE', 'the pull-up to VREF takes an open thermistor line to full scale (technical-notes.md section 6.4); the exact count is UNKNOWN, any count above the range test fails the same way'),
                  (0, 'INFERENCE', SG), (1023, 'INFERENCE', SV),
                  [('open', '118'), ('short_ground', '117'), ('short_vref', '118')], 'runs ' + koeo('ect', 117, 118) + '; ' + cont('ect', 117, 118)),
    'act': wiring('thermistor', 'FACT', TH, (1023, 'INFERENCE', 'the pull-up to VREF takes an open thermistor line to full scale (technical-notes.md section 6.4)'),
                  (0, 'INFERENCE', SG), (1023, 'INFERENCE', SV),
                  [('open', '113'), ('short_ground', '112'), ('short_vref', '113')], 'runs ' + koeo('act', 112, 113) + '; ' + cont('act', 112, 113)),
    'tp': wiring('ratiometric', 'FACT', 'research/05-hardware-io/technical-notes.md section 6.3: a three-wire potentiometer on VREF and SIG RTN',
                 (0, 'INFERENCE', OPEN0), (0, 'INFERENCE', SG), (1023, 'INFERENCE', SV),
                 [('open', '122'), ('short_ground', '122'), ('short_vref', '123')], 'runs ' + koeo('tp', 122, 123) + '; ' + cont('tp', 122, 123)),
    'maf': wiring('absolute', 'INFERENCE', 'research/05-hardware-io/technical-notes.md section 6.2: a hot-wire meter with its own supply (VPWR) that drives the signal',
                  (0, 'INFERENCE', "Ford's strategy book: two-digit 66 'MAF sensor circuit open' is the continuous below-minimum code (research/10-sources/pdfs/GUFB-strategy-book.txt line 72940): an open signal wire reads low"),
                  (0, 'INFERENCE', SG), (1023, 'INFERENCE', SV),
                  [('open', '157'), ('short_ground', '157'), ('short_vref', '158')],
                  'runs ' + koeo('maf', 'none (KOEO wants the meter low)', 158) + '; ' + cont('maf', 157, 158) + '. 157 is a running test only'),
    'pfe': wiring('ratiometric', 'INFERENCE', 'research/05-hardware-io/technical-notes.md section 6.6: a pressure sensor on VREF and SIG RTN, analogue; three wires as the EVP is INFERENCE',
                  (0, 'INFERENCE', OPEN0), (0, 'INFERENCE', SG), (1023, 'INFERENCE', SV),
                  [('open', '327'), ('short_ground', '327'), ('short_vref', '337')],
                  'runs ' + koeo('pfe', 327, 337) + '; ' + cont('pfe', '326 and 327', 337)),
    'nds': wiring('switch', 'FACT', "Ford's strategy book (research/10-sources/pdfs/GUFB-strategy-book.txt line 49525): a non-electronic automatic has a two-state switch on the selector, drive 5 V and neutral 0 V; 1GAA reads drive at or above half scale (cmpw 0x8000 with the NDS word 0x0116 at 0x6649-0x6653 sets Re7.7)",
                  (1023, 'INFERENCE', "an open NDS line reads as drive: Ford's 1994-95 text for 522 is 'not in park or neutral during KOEO, or P/N switch open' (emulator/definitions/codes/ford-eec-iv-3digit.toml), and the strategy book's two-digit 67 is 'NDS circuit open' (GUFB-strategy-book.txt line 72940); drive is the 5 V state, so the module's bias pulls the open line up; the exact count is UNKNOWN, any count at or above 512 reads drive"),
                  (0, 'INFERENCE', SG + ': neutral, no code'), (1023, 'INFERENCE', SV + ': drive'),
                  [('open', '522'), ('short_vref', '522')], 'runs ' + koeo('nds', 'none (neutral)', 522) + '; ' + cont('nds', 'none', 'none running: 522 is a KOEO test')),
}

lines = open(path).read().split('\n')
done = set()
for i, l in enumerate(lines):
    m = re.match(r'^(\w+)\s*=\s*\{ pin = "ad:', l)
    if m and m.group(1) in W and 'class =' not in l:
        assert l.endswith(' }'), l[-40:]
        lines[i] = l[:-2] + W[m.group(1)] + ' }'
        done.add(m.group(1))
open(path, 'w').write('\n'.join(lines))
print('wired', sorted(done))
