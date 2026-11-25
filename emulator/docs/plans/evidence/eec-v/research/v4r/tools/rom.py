"""rom.py: byte access and eec-dis wrapper for the 8065 images (V4-R static trace).

Banked 256 KB images: bank b at file offset slot(b)*0x10000, slots 0,1,8,9 -> 0..3.
112 KB images: two 56 KB chunks, each 0x2000-0xFFFF, file order given per family.
"""
import os, re, subprocess, functools

HERE = os.path.dirname(os.path.abspath(__file__))
DIS = __import__('os').environ.get('EEC_DIS', 'eec-dis')
R = __import__('os').environ.get('EEC_CALIBRATIONS', 'research/09-calibrations')
IMAGES = {
    'RUTH': R + '/ATAFF/roms/RUTH.bin',
    'PYAF2': R + '/PYAF2/roms/2L2AAC_PYAF246.256k.bin',
    'CBR2': R + '/RZAU1/roms/CBR2.bin',
    'MPON': R + '/RZASA/roms/MPON_200601b3b2.bin',
    'NGIC9A5': R + '/NGIC9/roms/12AF_NGIC9A5.256k.bin',
    'NGICA2Z': R + '/NGICA/roms/22VA_NGICA2Z.256k.bin',
    'DNL0': R + '/CVAF1/roms/DNL0_256k.bin',
    'JCOL': R + '/JCOL/roms/JCOL_170919c2_NW.bin',
    'MPAL6': R + '/MPAL6/roms/Roger_Stock.bin',
    'N9XJ6': R + '/N9XJ6/roms/WADC (updated to WADE)(N9XJ6D7).bin',
    'N9XL1': R + '/N9XL1/roms/WANA AU1 (N9XL1N6).bin',
    'BBS4': R + '/CDAN4/roms/BBS4.BIN',
    'FTE1': R + '/CDAN4/roms/FTE1.BIN',
    'RCX5': R + '/CDAN4/roms/RCX5.BIN',
    'JJE1': R + '/CDAN6/roms/JJE1.BIN',
    'XDT2': R + '/CQAB1/roms/XDT2.BIN',
    'A4X2': R + '/CCAQA/roms/A4X2.BIN',
    'VML0': R + '/CCAQA/roms/VML0.BIN',
}
ORDER112 = {'BBS4': [1, 8], 'FTE1': [1, 8], 'RCX5': [1, 8], 'JJE1': [1, 8], 'A4X2': [1, 8],
            'VML0': [1, 8], 'XDT2': [8, 1]}


@functools.lru_cache(None)
def data(name):
    return open(IMAGES[name], 'rb').read()


def off(name, bank, addr):
    d = data(name)
    if len(d) == 262144:
        return {0: 0, 1: 1, 8: 2, 9: 3}[bank] * 0x10000 + addr
    order = ORDER112[name]
    return order.index(bank) * 0xE000 + (addr - 0x2000)


def b(name, bank, addr):
    return data(name)[off(name, bank, addr)]


def w(name, bank, addr):
    return b(name, bank, addr) | b(name, bank, addr + 1) << 8


def hexs(name, bank, addr, n):
    return ' '.join('%02X' % b(name, bank, addr + i) for i in range(n))


LINE = re.compile(r'^([0-9a-f]):([0-9a-f]{4}): ([0-9a-f]{2}(?:,[0-9a-f]{2})*)\s*(.*)$')


@functools.lru_cache(None)
def dis(name, bank, addr, count=40):
    out = subprocess.run([DIS, IMAGES[name], '%x:%x' % (bank, addr), str(count)],
                         capture_output=True, text=True).stdout
    res = []
    for ln in out.splitlines():
        m = LINE.match(ln)
        if m:
            res.append((int(m.group(1), 16), int(m.group(2), 16), m.group(3),
                        m.group(4).strip()))
    return res


def show(name, bank, addr, count=40):
    for bk, a, by, txt in dis(name, bank, addr, count):
        print('%x:%04x: %-22s %s' % (bk, a, by, txt))
