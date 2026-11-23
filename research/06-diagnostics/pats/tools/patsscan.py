#!/usr/bin/env python3
"""Print the PATS values of every public EEC-V image (research/06-diagnostics/pats.md).

Run from the repo root:  python3 research/06-diagnostics/pats/tools/patsscan.py [research/09-calibrations]

It only reads the images. Addresses are bank:addr. 256 KB images are four 64 KB slots in bank
order [0, 1, 8, 9]. 112 KB images are two 0xE000 slots holding 2000-FFFF, in order [1, 8], except
XDT2, which is [8, 1].
"""
import fnmatch
import os
import re
import sys

ROOT = sys.argv[1] if len(sys.argv) > 1 else "research/09-calibrations"


class Img:
    def __init__(self, path):
        self.name = os.path.basename(path).split(".")[0]
        with open(path, "rb") as f:
            self.d = f.read()
        if len(self.d) == 0x40000:
            self.order, self.slot, self.base = [0, 1, 8, 9], 0x10000, 0
        else:
            self.order = [8, 1] if "XDT2" in path else [1, 8]
            self.slot, self.base = 0xE000, 0x2000

    def off(self, bank, addr):
        return self.order.index(bank) * self.slot + addr - self.base

    def b(self, bank, addr):
        return self.d[self.off(bank, addr)]

    def w(self, bank, addr):
        o = self.off(bank, addr)
        return self.d[o] | self.d[o + 1] << 8

    def bank(self, bank):
        o = self.order.index(bank) * self.slot
        return self.d[o:o + self.slot]

    def find(self, bank, pat):
        """Address of every regex match of pat in that bank."""
        return [m.start() + self.base for m in re.finditer(pat, self.bank(bank), re.S)]


def imgs(sub):
    """The EEC-V images whose catalogue path of 2026-11-22 (under roms/public/eec-v/) matches the
    glob sub, in that path's order; each is read where it is now, beside its ledger, as
    roms/MOVED.tsv gives it."""
    with open(os.path.join(ROOT, "roms/MOVED.tsv")) as f:
        rows = [l.split("\t") for l in f.read().splitlines()[1:]]
    old = sorted((o[len("public/eec-v/"):], n) for o, n, _ in rows if o.startswith("public/eec-v/"))
    return [Img(os.path.join(ROOT, n)) for o, n in old if fnmatch.fnmatchcase(o, sub)]


def sum_words(im, bank, lo, hi):
    return sum(im.w(bank, a) for a in range(lo, hi, 2)) & 0xFFFF


def ngic9():
    print("## NGIC9 / NGICA (dantob)")
    print("cksum = the code checksum of Sub_0:450C, a word sum over bank 8 2000-FFFF, 1 2000-9FFF,"
          " 0 2000-FFFF and 9 2000-FEFF; 0000 is good")
    hdr = ["image", "9:FF13", "en 20C3", "fail 20C5", "rpm 20C8", "run 49D8", "grace 26B8",
           "rx0 20BE", "rxw 20C0", "pol 20D0", "tx 26BA", "26C0", "26C1", "7F5A", "26B1", "2659",
           "readers of 20C3", "cksum"]
    print("\t".join(hdr))
    for im in imgs("dantob/NGIC9/*.bin"):
        # 'cmpb R0,[Rf0+63]' = 9b f0 63 00: the two readers of the enable byte.
        sites = " ".join("8:%04X" % a for a in im.find(8, rb"\x9b\xf0\x63\x00"))
        ck = (sum_words(im, 8, 0x2000, 0x10000) + sum_words(im, 1, 0x2000, 0xA000)
              + sum_words(im, 0, 0x2000, 0x10000) + sum_words(im, 9, 0x2000, 0xFF00)) & 0xFFFF
        row = [im.name, "%02X" % im.b(9, 0xFF13), "%02X" % im.b(1, 0x20C3), "%02X" % im.b(1, 0x20C5),
               "%04X" % im.w(1, 0x20C8), "%04X" % im.w(1, 0x49D8), "%04X" % im.w(1, 0x26B8),
               "%04X" % im.w(1, 0x20BE), "%04X" % im.w(1, 0x20C0), "%02X" % im.b(1, 0x20D0),
               "%02X" % im.b(1, 0x26BA), "%02X" % im.b(1, 0x26C0), "%02X" % im.b(1, 0x26C1),
               "%02X" % im.b(1, 0x7F5A), "%02X" % im.b(1, 0x26B1), "%02X" % im.b(1, 0x2659),
               sites, "%04X" % ck]
        print("\t".join(row))


def rzasa():
    print("\n## RZASA / RZAU1 (mercury64)")
    print("\t".join(["image", "9:FF13", "bytes at 0:577C", "SET helper", "CLEAR helper", "DTC cfg 1:5430-5437"]))
    for im in imgs("mercury64/RZASA/*.bin"):
        o = im.off(0, 0x577C)
        # SET:   pushp; ldb Rc4,[Rea+90]; orb Rc4,80
        # CLEAR: pushp; ldb Rc4,[Rea+90]; an2b Rc4,7f
        st = " ".join("1:%04X" % a for a in im.find(1, rb"\xf2\xb3\xea\x90\xc4\x91\x80\xc4"))
        cl = " ".join("1:%04X" % a for a in im.find(1, rb"\xf2\xb3\xea\x90\xc4\x71\x7f\xc4"))
        cfg = im.d[im.off(1, 0x5430):im.off(1, 0x5438)].hex()
        print("\t".join([im.name, "%02X" % im.b(9, 0xFF13), im.d[o:o + 7].hex(), st, cl, cfg]))


# Each pattern holds the switch byte SW at the given offset from the match.
CDAN_SWITCH = {
    # pushp; cmpb R0,#SW; jne +0b   (PATS task head)
    "task": (rb"\xf2\x99(.)\x00\xd7\x0b", 2),
    # jnb B0,Rxx,+8; cmpb R0,#SW; je +3; orb Ryy,80   (injector-cut gate)
    "fuel": (rb"\x30.\x08\x99(.)\x00\xdf\x03\x91\x80.", 4),
    # cmpb R0,#SW; jne +5; ldb R46,1; sjmp   (boot init)
    "boot": (rb"\x99(.)\x00\xd7\x05\xb1\x01\x46\x20\x16", 1),
}


def cdan():
    print("\n## CDAN4 / CDAN6 / CQAB1 / CCAQA (eecanalyzer)")
    print("\t".join(["image", "1:FF13", "task SW", "fuel SW", "boot SW", "'60 12' hits", "'51 d4' hits"]))
    for im in imgs("eecanalyzer/*/*.BIN"):
        cells = [im.name, "%02X" % im.b(1, 0xFF13)]
        for pat, sw in CDAN_SWITCH.values():
            hits = ["%d:%04X=%02X" % (bk, a + sw, im.b(bk, a + sw)) for bk in im.order for a in im.find(bk, pat)]
            cells.append(" ".join(hits) or "-")
        for word in (b"\x60\x12", b"\x51\xd4"):  # P1260 and U1451 as DTC-table words
            cells.append(str(sum(len(im.find(bk, re.escape(word))) for bk in im.order)))
        print("\t".join(cells))


if __name__ == "__main__":
    ngic9()
    rzasa()
    cdan()
