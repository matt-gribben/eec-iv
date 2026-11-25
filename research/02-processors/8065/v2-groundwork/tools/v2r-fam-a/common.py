"""Shared helpers for v2r-fam-a static traces (stdlib only)."""
import os, re, subprocess
DIS = __import__('os').environ.get('EEC_DIS', 'eec-dis')
R = __import__('os').environ.get('EEC_CALIBRATIONS', 'research/09-calibrations')
IMGS = {
 'DNL0': R + '/CVAF1/roms/DNL0_256k.bin',
 'BNQ0': R + '/CVAF1/roms/Drosos_Stock.bin',
 'MEZ0': R + '/CVAF1/roms/Stock_Read_Cesar.bin',
 'JCOL': R + '/JCOL/roms/JCOL_170919c2_NW.bin',
 'HIA0': R + '/MPAL6/roms/Roger_Stock.bin',
}
ORDER = [0, 1, 8, 9]
LINE = re.compile(r'^([0-9a-f]):([0-9a-f]{4}): ((?:[0-9a-f]{2},)*[0-9a-f]{2})\s*(.*)$')
def banks(name):
    d = open(IMGS[name], 'rb').read()
    return {b: d[i*0x10000:(i+1)*0x10000] for i, b in enumerate(ORDER)}
def w(B, b, a):
    return B[b][a] | B[b][(a+1) & 0xFFFF] << 8
def dis(name, b, a, n=1):
    out = subprocess.run([DIS, IMGS[name], '%x:%x' % (b, a), str(n)], capture_output=True, text=True).stdout
    res = []
    for l in out.splitlines():
        m = LINE.match(l)
        if m:
            res.append((int(m.group(1), 16), int(m.group(2), 16), [int(x, 16) for x in m.group(3).split(',')], m.group(4).strip()))
    return res
