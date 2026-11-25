"""Dump little-endian words of bank b from lo to hi: words.py <tools> <name> <b> <lo> <hi>"""
import sys; sys.path.insert(0, sys.argv[1])
from common import *
B = banks(sys.argv[2]); b = int(sys.argv[3], 16); lo = int(sys.argv[4], 16); hi = int(sys.argv[5], 16)
row = []
for a in range(lo, hi, 2):
    row.append('%04x:%04x' % (a, w(B, b, a)))
    if len(row) == 8: print(' '.join(row)); row = []
if row: print(' '.join(row))
