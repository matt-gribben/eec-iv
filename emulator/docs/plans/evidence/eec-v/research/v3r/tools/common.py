"""Shared loading for the V3-R key census (stdlib only; run with python3 -I).

Images come from the group files of research/09-calibrations in the main checkout (PYAF2 merged
there on 0bfce5a; the eecv-research worktree at 39feb00 does not have it) plus P3M. The bank map
is the pinned eec-dis loader's own result (its header line), not a guess.
"""
import hashlib
import os
import re
import subprocess
import tomllib

MAIN = __import__('os').environ.get('EEC_ROOT', '.')
CAL = os.path.join(MAIN, 'research', '09-calibrations')
HERE = os.path.dirname(os.path.abspath(__file__))
DIS = __import__('os').environ.get('EEC_DIS', 'eec-dis')   # copy of sohc-roms release eec-dis, sha256 b42390c6...

GROUPS = ['ATAFF', 'CCAQA', 'CDAN4', 'CDAN6', 'CQAB1', 'CVAF1', 'JCOL', 'MPAL6', 'N9XJ6', 'N9XL1',
          'NGIC9', 'NGICA', 'PYAF2', 'RZASA', 'RZAU1']

HDR = re.compile(r'file slots hold banks ([0-9,]+)')


def images():
    """[(group, member, path, sha256_expected)] for every banked member, then P3M."""
    out = []
    for g in GROUPS:
        p = os.path.join(CAL, g, 'group.toml')
        with open(p, 'rb') as f:
            t = tomllib.load(f)
        for mk, mv in t['members'].items():
            out.append((g, mk, os.path.join(CAL, g, mv['image']), mv.get('sha256')))
    out.append(('P3MA', 'p3m', os.path.join(CAL, 'P3MA', 'roms', 'P3M.bin'), None))
    return out


def short(member):
    """A short display name for a member key."""
    s = member.split('-', 1)[1] if '-' in member else member
    return s


def bank_map(path):
    out = subprocess.run([DIS, path, '8:2000', '1'], capture_output=True, text=True).stdout
    m = HDR.search(out)
    if not m:
        raise SystemExit('no bank map for %s: %s' % (path, out[:200]))
    return [int(x) for x in m.group(1).split(',')]


class Image:
    def __init__(self, group, member, path, sha_exp=None):
        self.group, self.member, self.path = group, member, path
        data = open(path, 'rb').read()
        self.size = len(data)
        self.sha256 = hashlib.sha256(data).hexdigest()
        self.sha_ok = (sha_exp is None) or (sha_exp == self.sha256)
        self.order = bank_map(path)
        n = len(self.order)
        slot = len(data) // n
        self.banks = {}
        for i, b in enumerate(self.order):
            buf = bytearray(b'\xff' * 0x10000)
            chunk = data[i * slot:(i + 1) * slot]
            if slot == 0x10000:
                buf[:] = chunk
            else:   # 56 KB slots hold 0x2000-0xFFFF
                buf[0x2000:0x2000 + len(chunk)] = chunk
            self.banks[b] = buf

    def byte(self, b, a):
        return self.banks[b][a & 0xFFFF] if b in self.banks else 0xFF

    def word(self, b, a):
        return self.byte(b, a) | (self.byte(b, a + 1) << 8)

    @property
    def name(self):
        return short(self.member)


def load_all():
    return [Image(*x) for x in images()]


# VID block: never print bytes of 9:FF80-9:FF90 (VIN field, serials at positions 12-17).
def vin_safe(b, a):
    return not (b == 9 and 0xFF80 <= a <= 0xFF90)
