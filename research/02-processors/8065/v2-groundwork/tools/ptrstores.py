#!/usr/bin/env python3
"""ptrstores.py: find and resolve every RAM write in the walked code of an EEC-V (8065) image.

What it does
  1. Walks the code by recursive descent from reset, every vector word in every bank, the
     background task tables and the computed-dispatch tables named in the family notes. It
     follows ROMBANK transfers, `push imm; ret`, the `skip` opcode and the strategy's
     inline-argument helpers, and tracks the register bank (BANK0-3, PUSHP/POPP) per
     instruction. Decoding is done by the prebuilt `eec-dis`; this script only reads the
     operand bytes that `eec-dis` prints. A code address pushed with `push imm` (not followed
     by RET) is walked as an entry of its own. If no BANK1-3 occurs in walked code (NGIC), an
     unknown register bank is taken as bank 0.
  2. Collects every instruction that writes data memory:
       ptr     st/stb/stw or pop through [Rx], [Rx++], [Rx+d8], [Rx+d16], Rx a register base
       abs     the same through [R0+d] at register bank 0 (an absolute address)
       bank    any direct destination that lands outside 0x00-0xFF: a byte-direct reference at
               register bank 1-3 (address = RB*0x100 + r), an odd word-direct reference
               (HWREF Table 6-6, emulator WordDirectA0::SelectsOddBank) or a word reference at
               RB 2-3. orb/an2b/incb/clrb at RB 3 land here: on the 8061/8065 no ALU op has a
               memory destination, so "bit ops through pointers" are always this form or st.
       inc     a [Rx++] pointer update whose pointer register sits outside bank 0
       stack   push/call/scall/pushp (reported with the SP values the ROM loads)
     A store at an unknown register bank (after a POPP the walk cannot pair) is listed once
     per possible bank.
  3. Resolves the target of each ptr store by backward def-use over the walked control-flow
     graph: ld/ldw/ldb/ldzbw, add/sub/and/or of immediates or resolved registers, clr/inc/dec,
     constant shifts, loads from ROM (data bank, or the ROMBANK prefix), loads from RAM words
     (the union of every writer of that word, found the same way), across calls (the callee's
     writes are followed back into the callee; a routine entry is followed back to each call
     site separately) and round loops (a loop-carried pointer is bounded by the compare or
     DJNZ count that ends the loop). The result per store is one of
       exact       a set of constant bases (FACT-grade: every def is an immediate or ROM word)
       range       an interval (loop bound, zero-extended byte index, ROM table min/max)
       superset    a set that holds every value of a ROM window read with an unknown index
       bound       a half-open interval from a monotone loop with no bound found (no wrap)
       exact-global a constant set taken from every writer of the base in walked code
       unresolved  with the reason and the instruction where the trace stopped
     Table-driven writers that a def-use pass cannot follow are modelled per image and marked
     "model": the RZASA boot table (8:2196) and RAM timer list (9:2f39), the NGIC init
     OR-table (1:8576) and RAM timer list (8:e908). Two more per-image models: the RZASA
     inline-argument word read by 0:f81f (the two bytes after each call to 0:f886, 0:fb36,
     0:fa6b), and block copies `ld Rv,[Rs++]; st Rv,[Rd++]` from ROM (values per address).
  4. Writes <image>.ptrstores.tsv (one row per store and register bank) and prints the
     coverage counts and every row that can reach the target addresses. An unresolved store
     whose base has a proven but wide bound is reported as "unresolved-wide" when a target
     lies inside that bound; column base_needed gives the base that would hit each target.
     Each store gets at most 5000 value searches and 15 s; a cap hit is reported as such.

Run (stdlib only; no build needed):
  python3 -I ptrstores.py                       # all four images, default targets
  python3 -I ptrstores.py CBR2 --targets 374,482,370
  python3 -I ptrstores.py NGIC9A5 NGICA2Z --targets b77
Options: --out DIR (default tools/out next to this file), --cache DIR (eec-dis cache,
default $TMPDIR/ptrstores-cache), --dis PATH (eec-dis binary), --rom-root DIR.

Limits (read before trusting a "no hit"):
  - Only walked code is scanned. Code reached only through a RAM jump target (RZASA 0x1004,
    NGIC 0x0B6C, written from a tester's request) is outside the ROM's decision.
  - A ptr store left unresolved is treated as writing nothing while other stores are resolved
    (it cannot be a def in the backward search). Each such store is listed with its reason,
    so a reader can see what the assumption covers.
  - Loop bounds assume the loop ends on the compare or DJNZ found; they are INFERENCE.
  - A store with several possible targets is a weak update (it may or may not write). A
    store whose several targets come only from a flow-insensitive base set ("exact-global")
    is not taken as a writer of registers 0x00-0xFF; such sets are wide over-estimates and
    would otherwise hide most register values.
  - A search that hits its budget, depth or time cap is reported as unresolved with that
    reason. Results can differ slightly between runs where a cap is hit.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from collections import defaultdict, Counter

HERE = os.path.dirname(os.path.abspath(__file__))
DEF_DIS = '/Users/matthew/Development/Personal/EEC-IV-Stuff/emulator/target/release/eec-dis'
# Each image sits beside its ledger: 09-calibrations/<strategy folder>/roms/<file>.
DEF_ROMS = os.path.normpath(os.path.join(HERE, '..', '..', '..', '..', '09-calibrations'))

# ----------------------------------------------------------------------------------------------
# Image configurations (from the family notes RZASA.md, NGIC9.md, NGICA2Z.md and their TSVs)
# ----------------------------------------------------------------------------------------------

def _ngic_state_tables():
    return [(0x3c98, 13), (0x3cb2, 17), (0x3cd4, 10), (0x3ce8, 5), (0x3cf2, 3), (0x3cf8, 8), (0x3d08, 9)]

IMAGES = {
    'CBR2': dict(
        family='RZASA', file='RZAU1/roms/CBR2.bin', order=[0, 1, 8, 9], data_bank=1,
        # task-list words 1:a990-1:abd5 minus the list-pointer table 1:abbc-abc1 (RZASA-05)
        tasks=(0xa990, 0xabd6, {0xabbc, 0xabbe, 0xabc0}),
        # message jump table 1:af30 (15 words, bank 0) and service table 1:9656 (20 x id,lo,hi)
        word_tables=[(1, 0xaf30, 15, 0)], svc_tables=[(1, 0x9656, 20, 0)],
        # continuations of computed jumps (RZASA-06)
        extra=['0:6277', '0:6501', '0:66f1', '0:7389', '0:bbb5', '0:bf00'],
        inline={'0:f886': [2], '0:fb36': [2], '0:fa6b': [2], '9:6c0f': [7], '0:f60d': [4], '0:e4a3': [9],
                '0:e52d': [4], '0:e53e': [4], '0:f69c': [7], '0:f6f4': [7], '0:f7e3': [1], '0:f7e9': [1]},
        ram=[(0x0024, 0x1fff), (0xf000, 0xf4c1)],   # 0xF000-0xF4C1 is RAM in data bank 1 (RZASA-75)
        models=['rzasa_boot_table', 'rzasa_timer_list'], boot_table_site='8:21ab',
        # 0:f81f reads the two inline bytes after the call to a 2-byte helper into R2a/R2b
        # (ldb R2a,[R26++]; ldb R2b,[R26++] with R26 = [R20+4], written back +2)
        inline_words={'0:f832': (0x2a, ['0:f886', '0:fb36', '0:fa6b'], 0)},
    ),
    'MPON': dict(
        family='RZASA', file='RZASA/roms/MPON_200601b3b2.bin', order=[0, 1, 8, 9], data_bank=1,
        tasks=(0xaa20, 0xac66, {0xac4c, 0xac4e, 0xac50}),
        word_tables=[(1, 0xafc0, 15, 0)], svc_tables=[(1, 0x96e0, 20, 0)],
        extra=['0:6277', '0:6501', '0:66f1', '0:7389', '0:bbb5', '0:bf00'],
        inline={'0:f887': [2], '0:fb37': [2], '0:fa6c': [2], '9:6cb3': [7], '0:f60e': [4], '0:e4a4': [9],
                '0:e52e': [4], '0:e53f': [4], '0:f69d': [7], '0:f6f5': [7], '0:f7e4': [1], '0:f7ea': [1]},
        ram=[(0x0024, 0x1fff), (0xf000, 0xf4c1)],
        models=['rzasa_boot_table', 'rzasa_timer_list'], boot_table_site='8:21ab',
        inline_words={'0:f833': (0x2a, ['0:f887', '0:fb37', '0:fa6c'], 0)},
    ),
    'NGIC9A5': dict(
        family='NGIC9', file='NGIC9/roms/12AF_NGIC9A5.256k.bin', order=[0, 1, 8, 9], data_bank=1,
        task_table=(0x84b4, 0x61),
        b0_tables=_ngic_state_tables(),
        svc_tables=[(1, 0x844a, 18, 0)],
        quad_tables=[(1, 0x81d2, 6, 0)],      # (flags, routine) x 6 (0:2320 ml2b 4): routine is pushed when flags bit1 set, bit0 clear
        extra=['8:4e5c', '8:4e6a', '8:4e6d', '8:318c', '8:306f', '8:ae71'],
        inline={'8:4653': [4], '8:4659': [4], '8:465e': [4], '8:4663': [4], '8:46fd': [4], '8:4703': [4],
                '8:4708': [4], '8:470d': [4], '0:5321': [2], '0:4b7f': [2], '0:4b0e': [2], '0:4b13': [2],
                '0:513b': [2], '0:432d': [4], '0:51cc': [4], '0:42e5': [4], '0:4258': [6], '0:4295': [6],
                '0:435d': [8], '0:420d': [8], '0:42e8': [6]},
        ram=[(0x0024, 0x1fff)],
        models=['ngic_timer_list', 'ngic_init_table'],
    ),
    'NGICA2Z': dict(
        family='NGICA2Z', file='NGICA/roms/22VA_NGICA2Z.256k.bin', order=[0, 1, 8, 9], data_bank=1,
        task_table=(0x84b4, 0x61),
        b0_tables=_ngic_state_tables(),
        svc_tables=[(1, 0x844a, 18, 0)],
        quad_tables=[(1, 0x81d2, 6, 0)],
        extra=['8:4e5c', '8:4e6a', '8:4e6d', '8:318c', '8:306f', '8:ae7d'],
        inline={'8:4653': [4], '8:4659': [4], '8:465e': [4], '8:4663': [4], '8:46fd': [4], '8:4703': [4],
                '8:4708': [4], '8:470d': [4], '0:5321': [2], '0:4b7f': [2], '0:4b0e': [2], '0:4b13': [2],
                '0:513b': [2], '0:432d': [4], '0:51cc': [4], '0:42e5': [4], '0:4258': [6], '0:4295': [6],
                '0:435d': [8], '0:420d': [8], '0:42e8': [6]},
        ram=[(0x0024, 0x1fff)],
        models=['ngic_timer_list', 'ngic_init_table'],
    ),
}
# RZASA: 0x0370 as README h.2 #7 first named it (a wrong sum, RZASA-a-1), its odd byte, and 0x03F0/0x03F1, the word that
# 0:2a16 'ldw R4a,[Rd4+70]' (a3,d4,70,4a; Rd4 = 0x0380, short +0x70) actually reads
DEFAULT_TARGETS = {'CBR2': [0x0370, 0x0371, 0x0374, 0x03F0, 0x03F1, 0x0482],
                   'MPON': [0x0370, 0x0371, 0x0374, 0x03F0, 0x03F1, 0x0482],
                   'NGIC9A5': [0x0B77], 'NGICA2Z': [0x0B77]}

# ----------------------------------------------------------------------------------------------
# Decoding through eec-dis
# ----------------------------------------------------------------------------------------------

LINE = re.compile(r'^([0-9a-f]):([0-9a-f]{4}): ((?:[0-9a-f]{2},)*[0-9a-f]{2})\s*(.*)$')


def kstr(k):
    return '%x:%04x' % k


def pk(s):
    b, a = s.split(':')
    return (int(b, 16), int(a, 16))


class Dis:
    def __init__(self, dis, rom, cache_file):
        self.dis, self.rom, self.cf = dis, rom, cache_file
        self.c = {}
        self.dirty = False
        if cache_file and os.path.exists(cache_file):
            try:
                with open(cache_file) as f:
                    self.c = {pk(k): tuple(v) for k, v in json.load(f).items()}
            except Exception:
                self.c = {}

    def save(self):
        if self.cf and self.dirty:
            os.makedirs(os.path.dirname(self.cf), exist_ok=True)
            with open(self.cf, 'w') as f:
                json.dump({kstr(k): v for k, v in self.c.items()}, f)

    def at(self, b, a):
        if (b, a) in self.c:
            return self.c[(b, a)]
        out = subprocess.run([self.dis, self.rom, '%x:%x' % (b, a), '64'], capture_output=True, text=True).stdout
        for l in out.splitlines():
            m = LINE.match(l)
            if not m:
                continue
            bb, aa = int(m.group(1), 16), int(m.group(2), 16)
            if aa < 0x2000:
                break
            self.c.setdefault((bb, aa), ([int(x, 16) for x in m.group(3).split(',')], m.group(4).strip()))
            self.dirty = True
        return self.c.get((b, a))

# ----------------------------------------------------------------------------------------------
# Operand structure from the instruction bytes (mirrors emulator/src/decode.rs decode_8065)
# ----------------------------------------------------------------------------------------------

def takes_alt(op):
    return 0x28 <= op <= 0x2F or 0xC8 <= op <= 0xCF or op == 0xEF or 0xF0 <= op <= 0xF3


class Ins:
    __slots__ = ('key', 'bys', 'text', 'ln', 'op', 'rombank', 'alt', 'signed', 'kind', 'alu', 'size',
                 'aop', 'b', 'd', 'target', 'reg', 'count', 'bank', '_i')

    def __init__(self, key, bys, text):
        self.key, self.bys, self.text, self.ln = key, bys, text, len(bys)
        self.rombank = None
        self.alt = self.signed = False
        self.alu = self.size = self.aop = self.b = self.d = self.target = self.reg = self.count = self.bank = None
        i = 0
        if bys[0] == 0x10 and len(bys) > 2:
            self.rombank = bys[1] & 0xF
            i = 2
        if bys[i] == 0xFE and len(bys) > i + 1:
            i += 1
            if takes_alt(bys[i]):
                self.alt = True
            else:
                self.signed = True
        op = bys[i]
        i += 1
        self.op = op
        self._i = i
        try:
            self._parse(op)
        except IndexError:
            self.kind = 'inv'

    # helpers
    def _u8(self):
        v = self.bys[self._i]
        self._i += 1
        return v

    def _u16(self):
        v = self.bys[self._i] | self.bys[self._i + 1] << 8
        self._i += 2
        return v

    def _a(self, op, imm_size):
        m = op & 3
        if m == 0:
            return ('dir', self._u8())
        if m == 1:
            return ('imm', self._u8() if imm_size == 1 else self._u16())
        x = self._u8()
        if m == 2:
            return ('ind', x) if x & 1 == 0 else ('inc', x & 0xFE)
        if x & 1 == 0:
            d = self._u8()
            return ('sidx', x, d - 256 if d >= 128 else d)
        return ('lidx', x & 0xFE, self._u16())

    def _parse(self, op):
        self.kind = 'other'
        if op == 0x00:
            self.kind = 'skip'
        elif op in (0x01, 0x02, 0x03, 0x05, 0x06, 0x07, 0x11, 0x12, 0x13, 0x15, 0x16, 0x17):
            self.kind = 'unary'
            self.alu = {1: 'clr', 2: 'cpl', 3: 'neg', 5: 'dec', 6: 'ext', 7: 'inc'}[op & 0xF]
            self.size = 1 if op >= 0x10 else 2
            self.reg = self._u8()
        elif op in (0x08, 0x09, 0x0A, 0x0C, 0x0D, 0x0E, 0x18, 0x19, 0x1A):
            self.kind = 'shift'
            self.alu = {8: 'shr', 9: 'shl', 0xA: 'asr', 0xC: 'shr', 0xD: 'shl', 0xE: 'asr'}[op & 0xF]
            self.size = 1 if op >= 0x10 else (4 if op >= 0x0C else 2)
            n = self._u8()
            self.count = ('imm', n) if n < 16 else ('dir', n)
            self.reg = self._u8()
        elif op == 0x0F:
            self.kind = 'norm'
            self.count = ('dir', self._u8())
            self.reg = self._u8()
            self.size = 4
        elif 0x20 <= op <= 0x2F:
            lo = self._u8()
            disp = ((op & 7) << 8) | lo
            if disp & 0x400:
                disp -= 0x800
            self.target = (self.key[1] + self.ln + disp) & 0xFFFF
            self.kind = 'sjmp' if op & 8 == 0 else 'scall'
        elif 0x30 <= op <= 0x3F:
            self.reg = self._u8()
            disp = self._u8()
            disp = disp - 256 if disp >= 128 else disp
            self.target = (self.key[1] + self.ln + disp) & 0xFFFF
            self.kind = 'jcc'
        elif 0x40 <= op <= 0x5F:
            self.kind = 'alu3'
            self.size = 2 if op < 0x50 else 1
            self.alu = ['and', 'add', 'sub', 'mul'][(op >> 2) & 3]
            self.aop = self._a(op, self.size)
            self.b = self._u8()
            self.d = self._u8()
        elif 0x60 <= op <= 0x7F:
            self.kind = 'alu2'
            self.size = 2 if op < 0x70 else 1
            self.alu = ['and', 'add', 'sub', 'mul'][(op >> 2) & 3]
            self.aop = self._a(op, self.size)
            self.b = self._u8()
        elif 0x80 <= op <= 0x9F:
            self.kind = 'alu2'
            self.size = 2 if op < 0x90 else 1
            self.alu = ['or', 'xor', 'cmp', 'div'][(op >> 2) & 3]
            self.aop = self._a(op, self.size)
            self.b = self._u8()
        elif 0xA0 <= op <= 0xBF:
            word = op < 0xB0
            sel = (op >> 2) & 3
            if sel == 0:
                self.kind = 'ld'
                self.alu = 'ld'
                self.size = 2 if word else 1
                self.aop = self._a(op, self.size)
            elif sel == 3:
                self.kind = 'ld'
                self.alu = 'ldzbw' if word else 'ldsbw'
                self.size = 2
                self.aop = self._a(op, 1)
            else:
                self.kind = 'alu2'
                self.size = 2 if word else 1
                self.alu = 'adc' if sel == 1 else 'sbb'
                self.aop = self._a(op, self.size)
            self.b = self._u8()
        elif op in (0xC1, 0xC5, 0xCD):
            self.kind = 'inv'
        elif 0xC0 <= op <= 0xC7:
            self.kind = 'st'
            self.size = 2 if op < 0xC4 else 1
            self.aop = self._a(op, self.size)
            self.b = self._u8()
        elif 0xC8 <= op <= 0xCB:
            self.kind = 'push'
            self.size = 2
            self.aop = self._a(op, 2)
        elif 0xCC <= op <= 0xCF:
            self.kind = 'pop'
            self.size = 2
            self.aop = self._a(op, 2)
        elif 0xD0 <= op <= 0xDF:
            disp = self._u8()
            disp = disp - 256 if disp >= 128 else disp
            self.target = (self.key[1] + self.ln + disp) & 0xFFFF
            self.kind = 'jcc'
        elif op == 0xE0:
            self.reg = self._u8()
            disp = self._u8()
            disp = disp - 256 if disp >= 128 else disp
            self.target = (self.key[1] + self.ln + disp) & 0xFFFF
            self.kind = 'djnz'
            self.size = 1
        elif op in (0xE7, 0xEF):
            disp = self._u16()
            disp = disp - 0x10000 if disp >= 0x8000 else disp
            self.target = (self.key[1] + self.ln + disp) & 0xFFFF
            self.kind = 'jump' if op == 0xE7 else 'call'
        elif op == 0xF0:
            self.kind = 'ret'
        elif op == 0xF1:
            self.kind = 'retei'
        elif op == 0xF2:
            self.kind = 'pushp'
        elif op == 0xF3:
            self.kind = 'popp'
        elif op in (0xF4, 0xF5, 0xF6, 0xFD):
            self.kind = 'bank'
            self.bank = {0xF4: 0, 0xF5: 1, 0xF6: 2, 0xFD: 3}[op]
        elif op in (0xF7, 0xF8, 0xF9, 0xFA, 0xFB, 0xFC, 0xFF):
            self.kind = 'other'
        else:
            self.kind = 'inv'
        if self.text.startswith('!INV') or self.text == '':
            self.kind = 'inv'


# physical address of a direct register operand (emulator cpu65.rs rmap, SelectsOddBank)
def phys(r, size, rb):
    if size == 1:
        return (rb << 8) | r
    bank = (rb & 2) | (r & 1)
    return (bank << 8) | (r & 0xFE)


def pphys(r, rb):
    return (rb << 8) | (r & 0xFE)


RBS_ALL = (0, 1, 2, 3)


def rb_list(states):
    out = set()
    for s in states:
        if s == '?':
            out.update(RBS_ALL)
        else:
            out.add(s)
    return sorted(out)

# ----------------------------------------------------------------------------------------------
# Value domain: constant set, interval, or unresolved (with reason); loop markers
# ----------------------------------------------------------------------------------------------

CAP = 512
STORE_SECONDS = 15     # wall-clock cap per store resolution (a cap hit is reported, never hidden)


class V:
    __slots__ = ('c', 'lo', 'hi', 'why', 'loops', 'notes')

    def __init__(self, c=None, lo=None, hi=None, why=None, loops=frozenset(), notes=frozenset()):
        self.c, self.lo, self.hi, self.why, self.loops, self.notes = c, lo, hi, why, loops, notes

    @staticmethod
    def const(*xs):
        return V(c=frozenset(x & 0xFFFF for x in xs))

    @staticmethod
    def iv(lo, hi, note=None):
        # intervals are modular: lo may be negative (a signed index), width below 64K
        return V(lo=lo, hi=hi, notes=frozenset([note]) if note else frozenset())

    @staticmethod
    def unk(why):
        return V(why=why)

    @staticmethod
    def loop(key):
        return V(loops=frozenset([key]))

    def is_const(self):
        return self.c is not None and self.why is None and self.lo is None

    def is_iv(self):
        return self.lo is not None and self.why is None

    def is_unk(self):
        return self.why is not None

    def is_empty(self):
        return self.c is None and self.lo is None and self.why is None

    def bounds(self):
        if self.why is not None:
            return None
        if self.lo is not None:
            return (self.lo, self.hi)
        if self.c:
            return (min(self.c), max(self.c))
        return None

    def with_notes(self, notes):
        v = V(self.c, self.lo, self.hi, self.why, self.loops, self.notes | frozenset(notes))
        return v

    def strip_loops(self):
        return V(self.c, self.lo, self.hi, self.why, frozenset(), self.notes)

    def desc(self, width=None):
        if self.why is not None:
            return 'unresolved'
        if self.lo is not None:
            return '0x%04x..0x%04x' % (self.lo, self.hi)
        if self.c is not None:
            xs = sorted(self.c)
            s = ','.join('0x%04x' % x for x in xs[:24])
            if len(xs) > 24:
                s += ',...(%d)' % len(xs)
            return s
        return 'none'


def join(vs):
    c = set()
    lo = hi = None
    why = []
    loops = set()
    notes = set()
    any_val = False
    for v in vs:
        loops |= v.loops
        notes |= v.notes
        if v.why is not None:
            why.append(v.why)
            continue
        if v.c is not None:
            c |= v.c
            any_val = True
        if v.lo is not None:
            lo = v.lo if lo is None else min(lo, v.lo)
            hi = v.hi if hi is None else max(hi, v.hi)
            any_val = True
    if why:
        uniq = []
        for w in why:
            if w not in uniq:
                uniq.append(w)
        return V(why='; '.join(uniq[:4]) + (' (+%d more)' % (len(uniq) - 4) if len(uniq) > 4 else ''),
                 loops=frozenset(loops), notes=frozenset(notes))
    if not any_val:
        return V(loops=frozenset(loops), notes=frozenset(notes))
    if lo is not None or len(c) > CAP:
        allv = list(c) + ([lo, hi] if lo is not None else [])
        return V(lo=min(allv), hi=max(allv), loops=frozenset(loops), notes=frozenset(notes))
    return V(c=frozenset(c), loops=frozenset(loops), notes=frozenset(notes))


def binop(a, b, f, name):
    """Apply f to constant sets; intervals only for add/sub; else unresolved."""
    loops = a.loops | b.loops
    notes = a.notes | b.notes
    if a.why is not None or b.why is not None:
        return V(why=a.why or b.why, loops=loops, notes=notes)
    if a.is_empty() or b.is_empty():
        return V(loops=loops, notes=notes)
    if a.c is not None and a.lo is None and b.c is not None and b.lo is None and len(a.c) * len(b.c) <= 4096:
        return join([V(c=frozenset(f(x, y) & 0xFFFF for x in a.c for y in b.c), loops=loops, notes=notes)])
    ab, bb = a.bounds(), b.bounds()
    if name in ('add', 'sub'):
        if name == 'add':
            lo, hi = ab[0] + bb[0], ab[1] + bb[1]
        else:
            lo, hi = ab[0] - bb[1], ab[1] - bb[0]
        if hi - lo >= 0xFFFF:
            return V(why='%s spans all 64K' % name, loops=loops, notes=notes)
        # keep the interval near 0..0xFFFF (modular)
        while lo > 0xFFFF:
            lo -= 0x10000
            hi -= 0x10000
        while hi < -0x8000:
            lo += 0x10000
            hi += 0x10000
        return V(lo=lo, hi=hi, loops=loops, notes=notes)
    if name == 'and':
        hs = [x[1] for x in (ab, bb) if x[0] >= 0]
        return V(lo=0, hi=min(hs) if hs else 0xFFFF, loops=loops, notes=notes)
    return V(why='%s of a range' % name, loops=loops, notes=notes)

# ----------------------------------------------------------------------------------------------
# The analysis
# ----------------------------------------------------------------------------------------------


class Image:
    def __init__(self, name, cfg, args):
        self.name, self.cfg = name, cfg
        self.rom_path = os.path.join(args.rom_root, cfg['file'])
        data = open(self.rom_path, 'rb').read()
        self.B = {b: data[i * 0x10000:(i + 1) * 0x10000] for i, b in enumerate(cfg['order'])}
        self.D = Dis(args.dis, self.rom_path, os.path.join(args.cache, name + '.dis.json'))
        self.inline = {pk(k): v for k, v in cfg.get('inline', {}).items()}
        self.ram = cfg['ram']
        self.inline_words = {pk(k): v for k, v in cfg.get('inline_words', {}).items()}
        self.data_bank = cfg['data_bank']

    def w(self, b, a):
        return self.B[b][a] | self.B[b][(a + 1) & 0xFFFF] << 8

    # -------------------------------------------------------------- seeds and walk
    def seeds(self):
        cfg = self.cfg
        S = [((8, 0x2000), 0, 'reset')]
        for bank in self.B:
            for p in range(40):
                S.append(((bank, self.w(bank, 0x2010 + 2 * p)), '?', 'vector %d:p%d' % (bank, p)))
        if 'tasks' in cfg:
            lo, hi, skip = cfg['tasks']
            for a in range(lo, hi, 2):
                if a in skip:
                    continue
                v = self.w(1, a)
                if v >= 0x2000:
                    S.append(((8, v), 0, 'task word 1:%04x' % a))
        if 'task_table' in cfg:
            base, n = cfg['task_table']
            for i in range(n):
                v = self.w(1, base + 2 * i)
                if v >= 0x2000:
                    S.append(((8, v), 0, 'task word 1:%04x' % (base + 2 * i)))
        for base, n in cfg.get('b0_tables', []):
            for i in range(n):
                v = self.w(0, base + 2 * i)
                if v >= 0x2000:
                    S.append(((0, v), 0, 'bank-0 state table 0:%04x' % (base + 2 * i)))
        for tb, base, n, cb in cfg.get('word_tables', []):
            for i in range(n):
                S.append(((cb, self.w(tb, base + 2 * i)), 0, 'jump table %x:%04x' % (tb, base + 2 * i)))
        for tb, base, n, cb in cfg.get('svc_tables', []):
            for i in range(n):
                S.append(((cb, self.w(tb, base + 3 * i + 1)), 0, 'service %02x (%x:%04x)' % (self.B[tb][base + 3 * i], tb, base + 3 * i)))
        for tb, base, n, cb in cfg.get('quad_tables', []):
            for i in range(n):
                fl, r = self.w(tb, base + 4 * i), self.w(tb, base + 4 * i + 2)
                if fl & 1 == 0 and fl & 2 and r >= 0x2000:
                    S.append(((cb, r), 0, 'computed call %x:%04x' % (tb, base + 4 * i)))
        for x in cfg.get('extra', []):
            S.append((pk(x), 0, 'note seed ' + x))
        return S

    def walk(self):
        self.ins = {}
        self.states = defaultdict(set)      # key -> set of rb ('?' allowed)
        self.preds = defaultdict(set)       # key -> set of (pred key, edge kind)
        self.callers = defaultdict(set)     # callee entry -> set of call-site keys
        self.retpoint = {}                  # call-site key -> list of return keys
        self.calltarget = {}                # call-site key -> callee key
        self.seedtag = {}
        self.stops = []
        visited = defaultdict(set)
        work = []
        for k, rb, tag in self.seeds():
            self.seedtag.setdefault(k, tag)
            work.append((k, (rb, ())))
        n = 0
        while work:
            k, st = work.pop()
            while True:
                if st in visited[k]:
                    break
                if len(visited[k]) > 24:
                    break
                visited[k].add(st)
                ins = self.get(k)
                if ins is None:
                    self.stops.append((k, 'no decode'))
                    break
                self.states[k].add(st[0])
                b, a = k
                nxt = (b, (a + ins.ln) & 0xFFFF)
                kd = ins.kind
                rb, pst = st
                if kd == 'inv':
                    self.stops.append((k, 'invalid'))
                    break
                if kd == 'bank':
                    self._edge(k, nxt, 'ft')
                    k, st = nxt, (ins.bank, pst)
                    continue
                if kd == 'pushp':
                    self._edge(k, nxt, 'ft')
                    k, st = nxt, (rb, (pst + (rb,))[-4:])
                    continue
                if kd == 'popp':
                    self._edge(k, nxt, 'ft')
                    k, st = nxt, ((pst[-1], pst[:-1]) if pst else ('?', ()))
                    continue
                if kd == 'skip':
                    t = (b, (a + 2) & 0xFFFF)
                    self._edge(k, t, 'ft')
                    k = t
                    continue
                if kd in ('ret', 'retei'):
                    p = self.pushimm_before(k)
                    if p is not None:
                        t = (b, p)
                        self._edge(k, t, 'jmp')
                        work.append((t, st))
                    break
                if kd == 'push' and ins.aop[0] == 'imm' and ins.aop[1] >= 0x2000:
                    # a pushed code address (continuation or later return target): walk it as
                    # an entry of its own; values there are taken flow-insensitively
                    t = (b, ins.aop[1])
                    nx = self.get((b, (a + ins.ln) & 0xFFFF))
                    if t not in self.seedtag and not (nx is not None and nx.kind in ('ret', 'retei')):
                        self.seedtag[t] = 'pushed address at %s' % kstr(k)
                        work.append((t, st))
                tb = ins.rombank if ins.rombank is not None else b
                if kd in ('sjmp', 'jump'):
                    t = (tb, ins.target)
                    if ins.target < 0x2000:
                        self.stops.append((k, 'jump into RAM %04x' % ins.target))
                        break
                    self._edge(k, t, 'jmp')
                    k = t
                    continue
                if kd in ('scall', 'call'):
                    t = (tb, ins.target)
                    if ins.target < 0x2000:
                        self.stops.append((k, 'call into RAM %04x' % ins.target))
                        self._edge(k, nxt, 'ft')
                        k = nxt
                        continue
                    self.callers[t].add(k)
                    self.calltarget[k] = t
                    work.append((t, (rb if rb != '?' else '?', ())))
                    rets = [(b, (a + ins.ln + L) & 0xFFFF) for L in self.inline.get(t, [0])]
                    self.retpoint[k] = rets
                    for r in rets[1:]:
                        self.preds[r].add((k, 'ret'))
                        work.append((r, st))
                    self.preds[rets[0]].add((k, 'ret'))
                    k = rets[0]
                    continue
                if kd in ('jcc', 'djnz'):
                    t = (tb, ins.target)
                    self._edge(k, t, 'br')
                    work.append((t, st))
                    self._edge(k, nxt, 'ft')
                    k = nxt
                    continue
                self._edge(k, nxt, 'ft')
                k = nxt
        self.D.save()
        # With no BANK1-3 anywhere in walked code, the register bank is always 0, so an
        # unknown bank (an interrupt entry, an unpaired POPP) is bank 0 (NGIC9-49).
        self.rb_fixed = not any(i.kind == 'bank' and i.bank != 0 for k, i in self.ins.items() if k in self.states)
        if self.rb_fixed:
            for k in self.states:
                if '?' in self.states[k]:
                    self.states[k] = (self.states[k] - {'?'}) | {0}
        # routine bodies: forward from every call target and seed, not into calls
        self.entries = set(self.callers) | set(self.seedtag)
        self.owner = defaultdict(set)
        self.body = {}
        succ = defaultdict(set)
        for k, ps in self.preds.items():
            for p, kind in ps:
                if kind != 'ret':
                    succ[p].add(k)
        self.succ = succ
        for e in self.entries:
            if e not in self.ins:
                continue
            seen = set([e])
            stack = [e]
            while stack:
                x = stack.pop()
                ins = self.ins.get(x)
                if ins is None:
                    continue
                nexts = set(succ.get(x, ()))
                if x in self.retpoint:
                    nexts |= set(self.retpoint[x])
                for y in nexts:
                    if y not in seen and y in self.ins:
                        seen.add(y)
                        stack.append(y)
            self.body[e] = seen
            for x in seen:
                self.owner[x].add(e)

    def _edge(self, a, b, kind):
        self.preds[b].add((a, kind))

    def get(self, k):
        if k in self.ins:
            return self.ins[k]
        if k[1] < 0x2000:
            return None
        r = self.D.at(*k)
        if r is None:
            return None
        ins = Ins(k, r[0], r[1])
        self.ins[k] = ins
        return ins

    def pushimm_before(self, k):
        # 'push imm; ret' (push imm is c9,lo,hi = 3 bytes)
        b, a = k
        p = self.ins.get((b, a - 3))
        if p is not None and p.kind == 'push' and p.aop[0] == 'imm' and p.aop[1] >= 0x2000:
            return p.aop[1]
        return None

    # -------------------------------------------------------------- write sets
    def direct_writes(self, ins, rb):
        """Physical (address, size) pairs of register-file writes (direct destinations and
        auto-increment pointer updates) for one register bank."""
        out = []
        kd = ins.kind
        if kd == 'unary':
            sz = ins.size
            if ins.alu == 'ext':
                sz = ins.size * 2
            out.append((phys(ins.reg, min(sz, 2), rb), sz))
        elif kd == 'shift':
            out.append((phys(ins.reg, min(ins.size, 2), rb), ins.size))
        elif kd == 'norm':
            out.append((phys(ins.reg, 2, rb), 4))
            out.append((phys(ins.count[1], 1, rb), 1))
        elif kd == 'alu3':
            sz = ins.size * 2 if ins.alu == 'mul' else ins.size
            out.append((phys(ins.d, min(sz, 2), rb), sz))
        elif kd == 'alu2':
            if ins.alu != 'cmp':
                sz = ins.size * 2 if ins.alu in ('mul', 'div') else ins.size
                out.append((phys(ins.b, min(sz, 2), rb), sz))
        elif kd == 'ld':
            out.append((phys(ins.b, ins.size, rb), ins.size))
        elif kd == 'pop' and ins.aop[0] == 'dir':
            out.append((phys(ins.aop[1], 2, rb), 2))
        elif kd == 'st' and ins.aop[0] == 'dir':
            # st/stb with a direct operand writes a register (e.g. 0:368c stb R0,R4c)
            out.append((phys(ins.aop[1], ins.size, rb), ins.size))
        elif kd == 'djnz':
            out.append((phys(ins.reg, 1, rb), 1))
        if ins.aop is not None and ins.aop[0] == 'inc':
            step = 2 if (ins.size == 2 and ins.alu != 'ldzbw' and ins.alu != 'ldsbw') else 1
            if ins.kind in ('push', 'pop'):
                step = 2
            out.append((pphys(ins.aop[1], rb), 2))
        return out

    def mem_store(self, ins):
        """(aop, size) if the instruction stores to data memory through an operand."""
        if ins.kind == 'st' and ins.aop[0] != 'dir' and ins.aop[0] != 'imm':
            return ins.aop, ins.size
        if ins.kind == 'pop' and ins.aop[0] not in ('dir', 'imm'):
            return ins.aop, 2
        return None

    def autoinc_step(self, ins):
        if ins.kind in ('push', 'pop'):
            return 2
        if ins.kind == 'ld' and ins.alu in ('ldzbw', 'ldsbw'):
            return 1
        return ins.size if ins.size in (1, 2) else 2

    # -------------------------------------------------------------- value analysis
    def is_rom(self, a, bank):
        if a < 0x2000:
            return False
        if bank == self.data_bank:
            for lo, hi in self.ram:
                if lo <= a <= hi:
                    return False
        return bank in self.B

    def rom_val(self, a, size, bank):
        if size == 1:
            return self.B[bank][a]
        return self.w(bank, a)

    def setup_analysis(self):
        self.prev_targets = {}      # (store key, rb) -> V of target addresses (prev pass)
        self.fixedvals = {}         # (store key, rb) -> {address: value} (models, block copies)
        self.deadline = time.time() + 3600
        self.wbytes = {}
        self.memstores = set()
        self.rbl = {}
        for k, ins in self.ins.items():
            if k not in self.states:
                continue
            rbs = rb_list(self.states[k])
            self.rbl[k] = rbs
            w = set()
            for rb in rbs:
                for a, sz in self.direct_writes(ins, rb):
                    for i in range(sz):
                        w.add((a + i) & 0xFFFF)
            self.wbytes[k] = frozenset(w)
            if self.mem_store(ins) is not None:
                self.memstores.add(k)
        self.writers = defaultdict(list)   # byte address -> list of (key, rb, base address, size, how)
        self.memo = {}
        self.inprog = set()
        self.budget = 0
        # callee may-write summaries (direct register writes), transitive
        self.mw_direct = {}
        for e, body in self.body.items():
            s = set()
            for x in body:
                ins = self.ins[x]
                for rb in rb_list(self.states.get(x, {0})):
                    for a, sz in self.direct_writes(ins, rb):
                        for i in range(sz):
                            s.add((a + i) & 0xFFFF)
            self.mw_direct[e] = s
        changed = True
        self.calls_in = {e: set(self.calltarget[x] for x in body if x in self.calltarget) for e, body in self.body.items()}
        self.mw = {e: set(s) for e, s in self.mw_direct.items()}
        while changed:
            changed = False
            for e in self.mw:
                for c in self.calls_in[e]:
                    if c in self.mw and not self.mw[c] <= self.mw[e]:
                        self.mw[e] |= self.mw[c]
                        changed = True
        self.mw_mem = {}

    def callee_may_write(self, callee, P, size):
        s = self.mw.get(callee)
        if s is None:
            return True
        if any(((P + i) & 0xFFFF) in s for i in range(size)):
            return True
        if P >= 0x0100:
            # resolved memory stores in the callee's transitive bodies
            m = self.mw_mem.get(callee)
            if m is None:
                m = set()
                seen = set()
                st = [callee]
                while st:
                    e = st.pop()
                    if e in seen or e not in self.body:
                        continue
                    seen.add(e)
                    for x in self.body[e]:
                        for rb in rb_list(self.states.get(x, {0})):
                            t = self.prev_targets.get((x, rb))
                            if t is not None and t[1] is not None and t[0] not in ('range', 'bound', 'superset'):
                                m.update(t[1])
                    st.extend(self.calls_in.get(e, ()))
                self.mw_mem[callee] = m
            if any(((P + i) & 0xFFFF) in m for i in range(size)):
                return True
        return False

    def multi_target(self, key, rb):
        t = self.prev_targets.get((key, rb))
        return t is not None and t[1] is not None and len(t[1]) > 1

    def writes_P(self, ins, rb, P, size, key):
        """Return list of (dest address, dest size, how) of writes by ins overlapping [P,P+size)."""
        hits = []
        wb = self.wbytes.get(key)
        if wb is None or any(((P + i) & 0xFFFF) in wb for i in range(size)):
            for a, sz in self.direct_writes(ins, rb):
                if a < P + size and P < a + sz:
                    hits.append((a, sz, 'reg'))
        if key not in self.memstores:
            return hits
        if P >= 0x24 and self.mem_store(ins) is not None and (key, rb) in self.fixedvals:
            _, sz = self.mem_store(ins)
            for x in self.fixedvals[(key, rb)]:
                if x < P + size and P < x + sz:
                    hits.append((x, sz, 'fixed'))
            return hits
        if P >= 0x24 and self.mem_store(ins) is not None:
            t = self.prev_targets.get((key, rb))
            # a register (below 0x100) is not taken as written by a store whose several targets
            # come only from a flow-insensitive base set (see Limits)
            if t is not None and t[0] == 'exact-global' and t[1] is not None and len(t[1]) > 1 and P < 0x100:
                return hits
            if t is not None and t[1] is not None and t[0] not in ('range', 'bound', 'superset'):
                _, sz = self.mem_store(ins)
                for x in t[1]:
                    if x < P + size and P < x + sz:
                        hits.append((x, sz, 'mem'))
        return hits

    def val_before(self, k, P, size, ctx=(), depth=0):
        """Value of the physical location [P, P+size) just before instruction k runs."""
        if P in (0, 1) and size <= 2 and P + size <= 2:
            return V.const(0)
        if 0x02 <= P < 0x24 and P not in (0x20, 0x22):
            return V.unk('SFR 0x%02x' % P)
        key = (k, P, size, ctx)
        if key in self.memo:
            return self.memo[key]
        if depth > 18:
            return V.unk('depth limit at %s' % kstr(k))
        self.budget += 1
        if self.budget > 5000:
            return V.unk('search budget')
        if time.time() > self.deadline:
            return V.unk('time limit (%ds per store)' % STORE_SECONDS)
        # backward search for reaching defs
        defs = []
        entries = []
        seen = set()
        work = list(self._preds_of(k, ctx))
        steps = 0
        while work:
            (x, kindx), c = work.pop()
            st = (x, kindx, c)
            if st in seen:
                continue
            seen.add(st)
            steps += 1
            if steps > 6000:
                return V.unk('search limit from %s' % kstr(k))
            ins = self.ins.get(x)
            if ins is None:
                continue
            if kindx == 'ret':
                # we stepped back over a call: x is the call site
                callee = self.calltarget.get(x)
                if callee is not None and self.callee_may_write(callee, P, size):
                    if len(c) >= 4:
                        defs.append(('unk', x, None, 'call depth at %s' % kstr(x)))
                        continue
                    for r in self._rets(callee):
                        work.append(((r, 'in'), c + (x,)))
                    if not self._rets(callee):
                        defs.append(('unk', x, None, 'callee %s has no return' % kstr(callee)))
                    continue
                work.extend(self._preds_of(x, c))
                if self._is_entry(x, c):
                    entries.append((x, c))
                continue
            hit = None
            for rb in self.rbl.get(x, (0,)):
                h = self.writes_P(ins, rb, P, size, x)
                if h:
                    hit = (rb, h)
                    defs.append(('def', x, (rb, h), c))
            if hit and not all(how == 'mem' and self.multi_target(x, rb) for (_, _, how) in hit[1]):
                continue
            work.extend(self._preds_of(x, c))
            if self._is_entry(x, c):
                entries.append((x, c))
        if self._is_entry(k, ctx):
            # the instruction asked about is itself an entry (e.g. a store at a dispatch target)
            entries.append((k, ctx))
        vals = []
        for d in defs:
            if d[0] == 'unk':
                vals.append(V.unk(d[3]))
                continue
            _, x, (rb, h), c = d
            for (a, sz, how) in h:
                vals.append(self.eval_def(x, rb, a, sz, how, P, size, c, depth + 1))
        for x, c in entries:
            vals.append(self.at_entry(x, P, size, depth + 1))
        if not vals:
            r = V.unk('no def reaches %s' % kstr(k))
        else:
            r = join(vals)
        if not r.loops:
            self.memo[key] = r
        return r

    def _preds_of(self, x, c):
        """Backward steps from x: list of ((pred, edge kind), ctx)."""
        out = [((p, kind), c) for p, kind in self.preds.get(x, ())]
        if x in self.callers and x in self.ins:
            # leave the callee: examine the call site itself next (it writes only the stack;
            # it may be a seed entry), with the context popped
            if c:
                out.append(((c[-1], 'cs'), c[:-1]))
            else:
                for site in self.callers[x]:
                    out.append(((site, 'cs'), ()))
        return out

    def _is_entry(self, x, c):
        if x in self.seedtag and not c:
            return True
        return False

    def _rets(self, callee):
        body = self.body.get(callee, ())
        return [x for x in body if self.ins[x].kind in ('ret', 'retei') and self.pushimm_before(x) is None]

    def at_entry(self, x, P, size, depth):
        """A seed entry (vector, task, table) is reached with no def on the path: use every
        writer of P in walked code (flow-insensitive), INFERENCE."""
        if P in (0x20, 0x22):
            return V.unk('stack pointer at entry %s' % kstr(x))
        return self.global_val(P, size, depth, 'entry %s (%s)' % (kstr(x), self.seedtag.get(x, '')))

    def global_val(self, P, size, depth, why):
        gkey = ('G', P, size)
        if gkey in self.memo:
            return self.memo[gkey]
        if gkey in self.inprog:
            return V(notes=frozenset(['cyclic RAM dependency on 0x%04x' % P]))
        if depth > 10:
            return V.unk('depth limit at %s' % why)
        self.inprog.add(gkey)
        ws = self.writers_of(P, size)
        vals = []
        for (k, rb, a, sz, how) in ws:
            vals.append(self.eval_def(k, rb, a, sz, how, P, size, (), depth + 1))
        self.inprog.discard(gkey)
        if not ws:
            r = V.unk('0x%04x: no writer in walked code (%s)' % (P, why))
        else:
            r = join(vals).strip_loops()
            if r.is_empty():
                r = V.unk('0x%04x: only cyclic writers' % P)
            r = r.with_notes(['global 0x%04x' % P])
        self.memo[gkey] = r
        return r

    def writers_of(self, P, size):
        out = []
        seen = set()
        for i in range(size):
            for w in self.writers.get((P + i) & 0xFFFF, ()):
                if w not in seen:
                    seen.add(w)
                    out.append(w)
        return out

    def operand_val(self, k, rb, aop, size, ctx, depth, rombank=None):
        t = aop[0]
        if t == 'imm':
            return V.const(aop[1])
        if t == 'dir':
            return self.val_before(k, phys(aop[1], min(size, 2), rb), min(size, 2), ctx, depth)
        if t in ('ind', 'inc'):
            base = self.val_before(k, pphys(aop[1], rb), 2, ctx, depth)
            return self.mem_read(k, base, 0, size, ctx, depth, rombank, aop[1], rb)
        if t == 'sidx':
            base = self.val_before(k, pphys(aop[1], rb), 2, ctx, depth)
            return self.mem_read(k, base, aop[2], size, ctx, depth, rombank, aop[1], rb)
        if t == 'lidx':
            base = self.val_before(k, pphys(aop[1], rb), 2, ctx, depth)
            return self.mem_read(k, base, aop[2], size, ctx, depth, rombank, aop[1], rb)
        return V.unk('operand')

    def mem_read(self, k, base, disp, size, ctx, depth, rombank, reg, rb):
        if base.why is not None:
            return V.unk('load through unresolved base (%s)' % base.why)
        if base.is_empty():
            return V(loops=base.loops)
        bank = rombank if rombank is not None else self.data_bank
        if base.c is not None and base.lo is None and len(base.c) <= 16:
            vals = []
            for b0 in base.c:
                a = (b0 + disp) & 0xFFFF
                vals.append(self.mem1(k, a, size, ctx, depth, bank))
            return join(vals).with_notes(base.notes)
        lo, hi = base.bounds()
        lo, hi = lo + disp, hi + disp
        if lo < 0 or hi > 0xFFFF:
            return V.unk('indexed load range wraps')
        if all(self.is_rom(a, bank) for a in (lo, hi)) and lo >= 0x2000 and hi - lo <= 0xFF:
            vs = set(self.rom_val(a, size, bank) for a in range(lo, hi + 1))
            return V(c=frozenset(vs), notes=frozenset(['every value in ROM %x:%04x-%04x' % (bank, lo, hi)]))
        if all(self.is_rom(a, bank) for a in (lo, hi)) and lo >= 0x2000 and hi - lo <= 0x2000:
            vs = [self.rom_val(a, size, bank) for a in range(lo, hi + 1)]
            return V.iv(min(vs), max(vs), 'ROM %x:%04x-%04x min/max' % (bank, lo, hi))
        return V.unk('load from RAM range 0x%04x-0x%04x' % (lo, hi))

    def mem1(self, k, a, size, ctx, depth, bank):
        if a < 0x24 and a not in (0, 1):
            return V.unk('SFR 0x%02x via pointer' % a)
        if a < 0x2 and size == 2:
            return V.const(0)
        if self.is_rom(a, bank):
            return V.const(self.rom_val(a, size, bank))
        if a >= 0x2000 and bank != self.data_bank:
            return V.unk('bank %x read' % bank)
        # RAM: flow-sensitive register/RAM value
        return self.val_before(k, a, size, ctx, depth)

    def eval_def(self, x, rb, a, sz, how, P, size, ctx, depth):
        """Value of [P,P+size) right after instruction x writes [a, a+sz)."""
        ikey = ('D', x, rb, a, sz, P, size, ctx)
        if ikey in self.inprog:
            return V.loop(('D', x, rb, a, sz, P, size))
        if ikey in self.memo:
            return self.memo[ikey]
        self.inprog.add(ikey)
        try:
            r = self._eval_def(x, rb, a, sz, how, P, size, ctx, depth)
        finally:
            self.inprog.discard(ikey)
        # memo only loop-free results
        if not r.loops:
            self.memo[ikey] = r
        return r

    def _eval_def(self, x, rb, a, sz, how, P, size, ctx, depth):
        ins = self.ins[x]
        iw = self.inline_words.get(x)
        if iw is not None and P == iw[0] and size == 2:
            return self.inline_word_value(x, iw, ctx)
        full = self.def_value(x, rb, a, sz, how, ctx, depth)
        # align the written value to the query
        if a == P and sz == size:
            return full
        if a <= P and P + size <= a + sz:
            sh = (P - a) * 8
            m = (1 << (size * 8)) - 1
            if full.is_const():
                return V(c=frozenset((v >> sh) & m for v in full.c), notes=full.notes)
            if size == 1 and full.is_iv() and sh == 0 and full.hi <= 0xFF:
                return full
            fb = full.bounds()
            if fb is not None and fb[0] >= 0 and (fb[0] >> sh) == (fb[1] >> sh):
                return V(c=frozenset([(fb[0] >> sh) & m]), notes=full.notes)
            return V.unk('part of %s at %s' % (ins.text, kstr(x)))
        # narrower write into a wider query (byte into word)
        if sz == 1 and size == 2 and a == P + 1 and ins.kind == 'ld' and ins.alu == 'ld' and ins.aop[0] == 'inc':
            prev = [q for q, kd in self.preds.get(x, ()) if kd == 'ft']
            if len(prev) == 1:
                pi = self.ins[prev[0]]
                if (pi.kind == 'ld' and pi.alu == 'ld' and pi.size == 1 and pi.aop == ins.aop
                        and phys(pi.b, 1, rb) == P and len(self.preds.get(x, ())) == 1):
                    base = self.val_before(prev[0], pphys(ins.aop[1], rb), 2, ctx, depth)
                    v = self.mem_read(prev[0], base, 0, 2, ctx, depth, pi.rombank, ins.aop[1], rb)
                    return v.with_notes(['byte pair read as a word at %s-%s' % (kstr(prev[0]), kstr(x))])
        if sz == 1 and size == 2 and P <= a <= P + 1:
            other = P + 1 if a == P else P
            ov = self.val_before(x, other, 1, ctx, depth)
            lo_v, hi_v = (full, ov) if a == P else (ov, full)
            return self.word_of_bytes(lo_v, hi_v, x)
        return V.unk('overlapping write %s at %s' % (ins.text, kstr(x)))

    @staticmethod
    def byte_set(v):
        """A byte's value as a small constant set, or (lo, hi), with unknown = 0..0xFF."""
        if v.is_const() and all(0 <= c <= 0xFF for c in v.c):
            return v.c, None
        if v.is_const():
            return frozenset(c & 0xFF for c in v.c), None
        b = v.bounds()
        if b is not None and 0 <= b[0] and b[1] <= 0xFF:
            return None, b
        return None, (0, 0xFF)

    def word_of_bytes(self, lo_v, hi_v, x):
        lc, lb = self.byte_set(lo_v)
        hc, hb = self.byte_set(hi_v)
        notes = set(lo_v.notes | hi_v.notes)
        if lo_v.why is not None:
            notes.add('low byte unknown (0..0xFF) at %s' % kstr(x))
        if hi_v.why is not None:
            notes.add('high byte unknown (0..0xFF) at %s' % kstr(x))
        if lc is not None and hc is not None and len(lc) * len(hc) <= CAP:
            return V(c=frozenset((h << 8) | l for h in hc for l in lc), notes=frozenset(notes))
        l0, l1 = (min(lc), max(lc)) if lc is not None else lb
        if hc is not None and len(hc) <= 4:
            return join([V(lo=(h << 8) | l0, hi=(h << 8) | l1) for h in hc]).with_notes(notes)
        h0, h1 = (min(hc), max(hc)) if hc is not None else hb
        if (h0, h1) == (0, 0xFF):
            return V(why='word from bytes with the high byte unknown at %s' % kstr(x), notes=frozenset(notes))
        return V(lo=(h0 << 8) | l0, hi=(h1 << 8) | l1, notes=frozenset(notes))

    def inline_word_value(self, x, iw, ctx):
        """The inline argument word read by a helper: the word at offset iw[2] after every
        call site of the helpers iw[1] (or only the call site in the context, if known)."""
        reg, helpers, off = iw
        hs = [pk(h) for h in helpers]
        sites = set()
        for h in hs:
            sites |= set(self.callers.get(h, ()))
        known = [c for c in ctx if c in sites]
        if known:
            sites = {known[-1]}
        vals = set()
        for c in sites:
            r = (c[1] + self.ins[c].ln + off) & 0xFFFF
            vals.add(self.w(c[0], r))
        if not vals:
            return V.unk('inline word with no call site')
        return V(c=frozenset(vals), notes=frozenset(['inline argument word after %d call site(s) of %s' % (len(sites), ','.join(helpers))]))

    def def_value(self, x, rb, a, sz, how, ctx, depth):
        """The value instruction x writes at [a, a+sz)."""
        ins = self.ins[x]
        kd = ins.kind
        if how == 'fixed':
            v = self.fixedvals.get((x, rb), {}).get(a)
            return V.unk('no fixed value') if v is None else V.const(v)
        if how == 'mem':
            if kd == 'st':
                return self.val_before(x, phys(ins.b, ins.size, rb), ins.size, ctx, depth)
            return V.unk('popped value at %s' % kstr(x))
        # pointer auto-increment update
        if ins.aop is not None and ins.aop[0] == 'inc' and pphys(ins.aop[1], rb) == a and sz == 2:
            step = self.autoinc_step(ins)
            old = self.val_before(x, a, 2, ctx, depth)
            return self.selfstep(x, rb, a, old, step, ctx, depth, 2)
        if kd == 'st':
            return self.val_before(x, phys(ins.b, ins.size, rb), ins.size, ctx, depth)
        if kd == 'ld':
            if ins.alu == 'ld':
                return self.operand_val(x, rb, ins.aop, ins.size, ctx, depth, ins.rombank)
            v = self.operand_val(x, rb, ins.aop, 1, ctx, depth, ins.rombank)
            if ins.alu == 'ldzbw':
                if v.is_const():
                    return V(c=frozenset(c & 0xFF for c in v.c), notes=v.notes)
                if v.is_iv() and v.hi <= 0xFF:
                    return v
                return V.iv(0, 0xFF, 'zero-extended byte at %s' % kstr(x))
            if v.is_const():
                return V(c=frozenset((c & 0xFF) | (0xFF00 if c & 0x80 else 0) for c in v.c), notes=v.notes)
            return V.unk('sign-extended byte at %s' % kstr(x))
        if kd == 'unary':
            if ins.alu == 'clr':
                return V.const(0)
            old = self.val_before(x, a, min(sz, 2), ctx, depth)
            if ins.alu in ('inc', 'dec'):
                return self.selfstep(x, rb, a, old, 1 if ins.alu == 'inc' else -1, ctx, depth, min(sz, 2))
            if old.is_const():
                m = 0xFF if ins.size == 1 else 0xFFFF
                if ins.alu == 'cpl':
                    return V(c=frozenset(~v & m for v in old.c), notes=old.notes)
                if ins.alu == 'neg':
                    return V(c=frozenset(-v & m for v in old.c), notes=old.notes)
            return V.unk('%s at %s' % (ins.text, kstr(x)))
        if kd == 'djnz':
            old = self.val_before(x, a, 1, ctx, depth)
            return self.selfstep(x, rb, a, old, -1, ctx, depth, 1)
        if kd == 'shift':
            if ins.count[0] != 'imm' or sz > 2:
                return V.unk('%s at %s' % (ins.text, kstr(x)))
            old = self.val_before(x, a, sz, ctx, depth)
            n = ins.count[1]
            m = 0xFF if sz == 1 else 0xFFFF
            if old.is_const():
                if ins.alu == 'shl':
                    return V(c=frozenset((v << n) & m for v in old.c), notes=old.notes)
                if ins.alu == 'shr':
                    return V(c=frozenset((v & m) >> n for v in old.c), notes=old.notes)
            if old.is_iv() and ins.alu == 'shr':
                return V(lo=old.lo >> n, hi=old.hi >> n, notes=old.notes)
            if old.is_iv() and ins.alu == 'shl' and (old.hi << n) <= m:
                return V(lo=old.lo << n, hi=old.hi << n, notes=old.notes)
            return V.unk('%s at %s' % (ins.text, kstr(x)))
        if kd in ('alu2', 'alu3'):
            if ins.alu in ('mul', 'div'):
                if sz > 2:
                    return V.unk('%s at %s' % (ins.text, kstr(x)))
            src = self.operand_val(x, rb, ins.aop, ins.size, ctx, depth, ins.rombank)
            if kd == 'alu2':
                old = self.val_before(x, phys(ins.b, ins.size, rb), ins.size, ctx, depth)
            else:
                old = self.val_before(x, phys(ins.b, ins.size, rb), ins.size, ctx, depth)
            m = 0xFF if ins.size == 1 else 0xFFFF
            op = ins.alu
            if kd == 'alu2' and op in ('add', 'sub') and src.is_const() and len(src.c) == 1 and old.loops:
                step = list(src.c)[0]
                if step >= 0x8000 and ins.size == 2:
                    step -= 0x10000
                if step >= 0x80 and ins.size == 1:
                    step -= 0x100
                return self.selfstep(x, rb, a, old, step if op == 'add' else -step, ctx, depth, ins.size)
            if op == 'add':
                r = binop(old, src, lambda p, q: (p + q) & m, 'add')
            elif op == 'sub':
                r = binop(old, src, lambda p, q: (p - q) & m, 'sub')
            elif op == 'and':
                if src.is_const() and old.why is not None and len(src.c) == 1:
                    return V.iv(0, list(src.c)[0], 'and-mask at %s' % kstr(x))
                r = binop(old, src, lambda p, q: p & q, 'and')
            elif op == 'or':
                r = binop(old, src, lambda p, q: p | q, 'or')
            elif op == 'xor':
                r = binop(old, src, lambda p, q: p ^ q, 'xor')
            elif op == 'adc':
                r = join([binop(old, src, lambda p, q: (p + q) & m, 'add'), binop(old, src, lambda p, q: (p + q + 1) & m, 'add')])
            elif op == 'sbb':
                r = join([binop(old, src, lambda p, q: (p - q) & m, 'sub'), binop(old, src, lambda p, q: (p - q - 1) & m, 'sub')])
            elif op == 'mul':
                r = binop(old, src, lambda p, q: (p * q) & m, 'mul')
            else:
                return V.unk('%s at %s' % (ins.text, kstr(x)))
            if r.why is not None and not r.why.endswith(kstr(x)):
                r = V(why='%s [via %s at %s]' % (r.why, ins.text, kstr(x)), loops=r.loops, notes=r.notes)
            return r
        if kd == 'pop':
            return V.unk('popped value at %s' % kstr(x))
        if kd == 'norm':
            return V.unk('norm at %s' % kstr(x))
        return V.unk('%s at %s' % (ins.text, kstr(x)))

    def selfstep(self, x, rb, a, old, step, ctx, depth, size=2):
        """x does a := a + step. If the old value carries this def's own loop marker, widen it
        to the loop bound (compare or DJNZ in the same routine)."""
        mine = [l for l in old.loops if l[1] == x and l[3] == a]
        base = old.strip_loops()
        others = frozenset(l for l in old.loops if not (l[1] == x and l[3] == a))
        m = 0xFF if size == 1 else 0xFFFF
        if not mine:
            if step >= 0:
                r = binop(base, V.const(step), lambda p, q: (p + q) & m, 'add')
            else:
                r = binop(base, V.const(-step), lambda p, q: (p - q) & m, 'sub')
            r.loops = others
            return r
        if base.why is not None:
            return V(why=base.why, loops=others)
        if base.is_empty():
            return V(why='loop with no entry value at %s' % kstr(x), loops=others)
        lo, hi = base.bounds()
        lim = self.loop_limit(x, rb, a, step, ctx, depth, size)
        if lim is None:
            if size == 1:
                return V(lo=0, hi=0xFF, notes=base.notes | {'byte loop counter at %s' % kstr(x)}, loops=others)
            note = 'MONOTONE: loop at %s steps %+d from entry %s with no bound found; assumes no 16-bit wrap' % (kstr(x), step, base.desc())
            if step > 0:
                return V(lo=lo, hi=0xFFFF, notes=base.notes | {note}, loops=others)
            return V(lo=0, hi=hi, notes=base.notes | {note}, loops=others)
        lv, note = lim
        if step > 0:
            r = V(lo=lo, hi=max(hi, lv), notes=base.notes | {note}, loops=others)
        else:
            r = V(lo=min(lo, lv), hi=hi, notes=base.notes | {note}, loops=others)
        return r

    def loop_limit(self, x, rb, a, step, ctx, depth, size=2):
        lkey = ('L', x, a, ctx)
        if lkey in self.inprog:
            return None
        self.inprog.add(lkey)
        try:
            owners = self.owner.get(x, ())
            body = set()
            for e in owners:
                body |= self.body.get(e, set())
            cands = []
            backs = [z for z in body if z[0] == x[0] and self.ins[z].kind in ('sjmp', 'jump', 'jcc', 'djnz')
                     and self.ins[z].target is not None and self.ins[z].target <= z[1]]

            def in_loop(y):
                return y[0] == x[0] and any(self.ins[z].target <= min(x[1], y[1]) and z[1] >= max(x[1], y[1]) for z in backs)
            for y in body:
                ins = self.ins[y]
                if ins.kind == 'alu2' and ins.alu == 'cmp' and in_loop(y):
                    for rby in rb_list(self.states.get(y, {0})):
                        sz = ins.size
                        if phys(ins.b, sz, rby) == a and (sz == size or (sz == 1 and size == 2)):
                            other = ('aop', ins.aop)
                        elif ins.aop[0] == 'dir' and phys(ins.aop[1], sz, rby) == a and (sz == size or (sz == 1 and size == 2)):
                            other = ('dir', ins.b)
                        else:
                            continue
                        if other[0] == 'aop':
                            v = self.operand_val(y, rby, ins.aop, sz, ctx, depth + 1)
                        else:
                            v = self.val_before(y, phys(ins.b, sz, rby), sz, ctx, depth + 1)
                        v = v.strip_loops()
                        if v.why is None and not v.is_empty():
                            cands.append((v, y))
            if cands:
                bs = [c[0].bounds() for c in cands]
                if step > 0:
                    lv = max(b[1] for b in bs)
                else:
                    lv = min(b[0] for b in bs)
                return lv, 'loop bound from compare at %s' % ','.join(kstr(c[1]) for c in cands[:3])
            # a bit test of the counter right after the step: the loop ends when bit k changes
            nx = self.ins.get((x[0], (x[1] + self.ins[x].ln) & 0xFFFF))
            if nx is not None and nx.kind == 'jcc' and 0x30 <= nx.op <= 0x3F:
                for rby in rb_list(self.states.get(x, {0})):
                    if phys(nx.reg, 1, rby) == a:
                        k = nx.op & 7
                        e = self.entry_val(('D', x, rb, a, size, a, size, ctx), x, a, size, ctx, depth + 1).strip_loops()
                        eb = e.bounds()
                        if eb is not None and step > 0:
                            return eb[1] + (2 << k), 'loop bound from bit test %s after %s (counter changes bit %d within 2^%d)' % (nx.text, kstr(x), k, k + 1)
            # another byte counter decremented and tested for zero inside the same loop
            # (the one nearest after the step first)
            for y in sorted(body, key=lambda z: (z[0] != x[0], (z[1] - x[1]) & 0xFFFF)):
                iy = self.ins[y]
                if y[0] == x[0] and iy.kind == 'unary' and iy.alu == 'dec' and iy.size == 1 and y != x:
                    ny = self.ins.get((y[0], (y[1] + iy.ln) & 0xFFFF))
                    if ny is None or ny.kind != 'jcc' or not (0xD0 <= ny.op <= 0xDF) or (ny.op & 0xF) not in (0x7, 0xF):
                        continue
                    # the loop's back branch must span both x and y
                    span = [z for z in body if z[0] == x[0] and self.ins[z].kind in ('sjmp', 'jump', 'jcc', 'djnz')
                            and self.ins[z].target is not None and self.ins[z].target <= min(x[1], y[1]) and z[1] >= max(x[1], y[1])]
                    if not span:
                        continue
                    for rby in rb_list(self.states.get(y, {0})):
                        ca = phys(iy.reg, 1, rby)
                        cnt = self.entry_val(('D', y, rby, ca, 1, ca, 1, ctx), y, ca, 1, ctx, depth + 1).strip_loops()
                        bd = cnt.bounds()
                        # a byte counter runs at most 256 times even when its start is unknown
                        n = 256 if (bd is None or bd[0] <= 0 or bd[1] > 0xFF) else bd[1]
                        return (self._djnz_bound(x, a, step, n, ctx, depth),
                                'loop bound from byte counter %s (%s) count %d' % (kstr(y), iy.text, n))
            # a decrement tested at once by a zero or sign branch: the loop ends at 0
            if step < 0:
                nx = self.ins.get((x[0], (x[1] + self.ins[x].ln) & 0xFFFF))
                if nx is not None and nx.kind == 'jcc' and 0xD0 <= nx.op <= 0xDF and (nx.op & 0xF) in (0x2, 0x6, 0x7, 0xA, 0xE, 0xF):
                    return 0, 'loop ends at zero or sign (%s after %s)' % (nx.text, kstr(x))
            # DJNZ count: a backward djnz that spans x
            for y in body:
                ins = self.ins[y]
                if ins.kind == 'djnz' and y[0] == x[0] and ins.target <= x[1] <= y[1]:
                    for rby in rb_list(self.states.get(y, {0})):
                        ca = phys(ins.reg, 1, rby)
                        cnt = self.entry_val(('D', y, rby, ca, 1, ca, 1, ctx), y, ca, 1, ctx, depth + 1)
                        cnt = cnt.strip_loops()
                        bd = cnt.bounds()
                        # a byte counter runs at most 256 times even when its start is unknown
                        n = 256 if (bd is None or bd[0] <= 0 or bd[1] > 0xFF) else bd[1]
                        return (self._djnz_bound(x, a, step, n, ctx, depth),
                                'loop bound from djnz count %d at %s' % (n, kstr(y)))
            return None
        finally:
            self.inprog.discard(lkey)

    def entry_val(self, own, k, P, size, ctx, depth):
        """Value of P before k on entry to a loop: the loop's own def(s) count as the loop
        (marked in progress) and the memo is set aside, so no whole-loop range leaks in."""
        owns = own if isinstance(own, list) else [own]
        saved = self.memo
        self.memo = {}
        added = [o for o in owns if o not in self.inprog]
        self.inprog.update(added)
        try:
            return self.val_before(k, P, size, ctx, depth)
        finally:
            for o in added:
                self.inprog.discard(o)
            self.memo = saved

    def _djnz_bound(self, x, a, step, n, ctx, depth):
        owns = [('D', x, r, a, 2, a, 2, ctx) for r in rb_list(self.states.get(x, {0}))]
        base = self.entry_val(owns, x, a, 2, ctx, depth + 1).strip_loops()
        bd = base.bounds()
        if bd is None:
            return 0xFFFF if step > 0 else 0
        # the value that comes round the back edge has at most n-1 steps
        return bd[1] + step * (n - 1) if step > 0 else bd[0] + step * (n - 1)

    # -------------------------------------------------------------- models (table writers)
    def models(self):
        """Table-driven writers: returns {(key, rb): (targets list, values dict, note)}."""
        out = {}
        for m in self.cfg.get('models', []):
            getattr(self, 'model_' + m)(out)
        return out

    def model_rzasa_boot_table(self, out):
        # 8:2196 ldw R26,tbl; loop: hi=[R26++]; if ff end; n=[R26++]; n x (lo=[R26++], v=[R26++]; stb v,[hi:lo])
        site = pk(self.cfg['boot_table_site'])
        ld = self.ins.get((8, 0x2196))
        if ld is None or ld.kind != 'ld' or ld.aop[0] != 'imm':
            return
        t = ld.aop[1]
        tg, vals = [], {}
        p = t
        while True:
            hi = self.B[1][p]
            p += 1
            if hi == 0xFF:
                break
            n = self.B[1][p]
            p += 1
            for _ in range(n if n else 256):
                lo, v = self.B[1][p], self.B[1][p + 1]
                p += 2
                tg.append(hi << 8 | lo)
                vals[hi << 8 | lo] = v
        out[(site, 0)] = (tg, vals, 'model: boot table 1:%04x-1:%04x (8:2196 ldw R26,%04x)' % (t, p - 1, t))

    def _find_ld_imm(self, reg, value):
        return sorted(k for k, ins in self.ins.items() if k in self.states and ins.kind == 'ld' and ins.alu == 'ld'
                      and ins.size == 2 and ins.aop == ('imm', value) and ins.b == reg)

    def model_rzasa_timer_list(self, out):
        # RAM timer list walked by 9:2f39 (CBR2; MPON 9:2fdd): ldw R34,list; ldw R36,first.
        # Record: flags, count (0 = skip); flags bit 1 aligns R36 to a word; then count timers,
        # each stored with stw/stb R3a,[R36++] (word when the current flags have bit 1); a timer
        # with flags bit 0 first reads 4-byte mask records, chained while their flags bit 4 is
        # set, and the last one read becomes the current flags. Flags 0 ends the list.
        for k, ins in sorted(self.ins.items()):
            if k not in self.states or not (ins.kind == 'ld' and ins.alu == 'ld' and ins.size == 2 and ins.aop[0] == 'imm' and ins.b == 0x34):
                continue
            nx = self.ins.get((k[0], k[1] + ins.ln))
            if nx is None or not (nx.kind == 'ld' and nx.alu == 'ld' and nx.aop[0] == 'imm' and nx.b == 0x36):
                continue
            body = set()
            for e in self.owner.get(k, ()):
                body |= self.body.get(e, set())
            sites = {}
            for x in body:
                i2 = self.ins[x]
                if i2.kind == 'st' and i2.aop == ('inc', 0x36) and i2.b == 0x3a:
                    sites[i2.size] = x
            if 1 not in sites or 2 not in sites:
                continue
            p, r = ins.aop[1], nx.aop[1]
            tw, tb = [], []
            B = self.B[self.data_bank]
            while True:
                f = B[p]
                p += 1
                if f == 0:
                    break
                n = B[p]
                p += 1
                if n == 0:
                    continue
                if f & 2:
                    r = (r + 1) & 0xFFFE
                for _ in range(n):
                    if f & 1:
                        while True:
                            f = B[p]
                            p += 4
                            if not f & 0x10:
                                break
                    if f & 2:
                        tw.append(r)
                        r += 2
                    else:
                        tb.append(r)
                        r += 1
            note = 'model: RAM timer list 1:%04x-1:%04x walked from %s, first timer 0x%04x' % (ins.aop[1], p - 1, kstr(k), nx.aop[1])
            out[(sites[2], 0)] = (tw, None, note + ', word timers')
            out[(sites[1], 0)] = (tb, None, note + ', byte timers')

    def model_ngic_timer_list(self, out):
        # RAM timer list (NGIC9-c2): records flags, address word [, mask byte, mask register]
        # until a 0 flags byte. The walker (8:e908 ldw R38,87b6) stores the new count with
        # stw R3e,[R3a] when flags bit 1 is set, else stb R3e,[R3a].
        for k in self._find_ld_imm(0x38, 0x87b6):
            body = self.body.get(k, set())
            sites = {}
            for x in body:
                ins = self.ins[x]
                if ins.kind == 'st' and ins.aop == ('ind', 0x3a) and ins.b == 0x3e:
                    sites[ins.size] = x
            if 1 not in sites or 2 not in sites:
                continue
            p = 0x87b6
            tw, tb = [], []
            while True:
                f = self.B[1][p]
                if f == 0:
                    break
                a = self.w(1, p + 1)
                p += 3
                if f & 1:
                    p += 2
                (tw if f & 2 else tb).append(a)
            note = 'model: RAM timer list 1:87b6-1:%04x walked from %s (%d records)' % (p, kstr(k), len(tw) + len(tb))
            out[(sites[2], 0)] = (tw, None, note + ', word records')
            out[(sites[1], 0)] = (tb, None, note + ', byte records')

    def model_ngic_init_table(self, out):
        # Init OR-table (NGIC9-16): ldw R24,8576; record = word W, word end; then (lo, bits)
        # pairs until end: [W&0xFF00 | lo] |= bits; next record pointer is the word at end;
        # 0xFFFF ends. Store: stb R2c,[R2a].
        for k in self._find_ld_imm(0x24, 0x8576):
            body = self.body.get(k, set())
            site = [x for x in body if self.ins[x].kind == 'st' and self.ins[x].aop == ('ind', 0x2a) and self.ins[x].size == 1]
            if len(site) != 1:
                continue
            p = 0x8576
            tg, bits = [], {}
            guard = 0
            while p != 0xFFFF and guard < 200:
                guard += 1
                W = self.w(1, p)
                end = self.w(1, p + 2)
                q = p + 4
                while q < end:
                    a = (W & 0xFF00) | self.B[1][q]
                    tg.append(a)
                    bits[a] = bits.get(a, 0) | self.B[1][q + 1]
                    q += 2
                p = self.w(1, end)
            out[(site[0], 0)] = (tg, None, 'model: init OR-table 1:8576 (%d entries; sets bits only)' % len(tg))

    # -------------------------------------------------------------- store collection and resolution
    def collect(self):
        self.stores = []    # dicts
        for k in sorted(self.ins):
            if k not in self.states:
                continue
            ins = self.ins[k]
            rbs = rb_list(self.states[k])
            unknown_rb = '?' in self.states[k]
            ms = self.mem_store(ins)
            for rb in rbs:
                if ms is not None:
                    aop, sz = ms
                    t = aop[0]
                    if t in ('sidx', 'lidx') and aop[1] == 0 and rb == 0:
                        cls = 'abs'
                    elif aop[1] == 0x20 and rb == 0:
                        cls = 'stack-rel'
                    else:
                        cls = 'ptr'
                    self.stores.append(dict(key=k, rb=rb, rbq=unknown_rb, cls=cls, form=t, size=sz, aop=aop, ins=ins))
                for a, sz in self.direct_writes(ins, rb):
                    if a >= 0x100 or (sz >= 2 and a < 0x100 and (a + sz) > 0x100):
                        self.stores.append(dict(key=k, rb=rb, rbq=unknown_rb, cls='bank' if not (ins.aop and ins.aop[0] == 'inc' and a == pphys(ins.aop[1], rb)) else 'inc',
                                                form='direct', size=sz, aop=None, ins=ins, addr=a))
                if ins.kind in ('push', 'call', 'scall', 'pushp'):
                    self.stores.append(dict(key=k, rb=rb, rbq=unknown_rb, cls='stack', form='stack', size=2, aop=None, ins=ins))

    def resolve_all(self, passes=3):
        model = self.models()
        self.model = model
        self.fixedvals = {}
        for pno in range(passes):
            self.memo = {}
            self.inprog = set()
            self.mw_mem = {}
            self.writers = defaultdict(list)
            # writer index from the previous pass
            for s in self.stores:
                k, rb = s['key'], s['rb']
                if s['cls'] in ('bank', 'inc'):
                    for i in range(s['size']):
                        self.writers[(s['addr'] + i) & 0xFFFF].append((k, rb, s['addr'], s['size'], 'reg'))
                elif s['cls'] in ('ptr', 'abs', 'stack-rel'):
                    t = self.prev_targets.get((k, rb))
                    # only stores resolved to a constant set (or a model) act as writers
                    if t is not None and t[1] is not None and t[0] not in ('range', 'bound', 'superset') and len(t[1]) <= 4096:
                        for x in t[1]:
                            for i in range(s['size']):
                                self.writers[(x + i) & 0xFFFF].append((k, rb, x, s['size'], 'mem'))
            # registers 0x24-0xFF written at bank 0 (for flow-insensitive register values)
            for k, ins in self.ins.items():
                if k not in self.states:
                    continue
                for rb in rb_list(self.states[k]):
                    for a, sz in self.direct_writes(ins, rb):
                        if a < 0x100:
                            for i in range(sz):
                                self.writers[(a + i) & 0xFFFF].append((k, rb, a, sz, 'reg'))
            for (k, rb), vals in self.fixedvals.items():
                sz = self.mem_store(self.ins[k])[1]
                for x in vals:
                    for i in range(sz):
                        self.writers[(x + i) & 0xFFFF].append((k, rb, x, sz, 'fixed'))
            new = {}
            newfixed = {}
            for s in self.stores:
                if s['cls'] not in ('ptr', 'abs', 'stack-rel'):
                    continue
                self.budget = 0
                self.deadline = time.time() + STORE_SECONDS
                r = self.resolve_store(s, model)
                s['res'] = r
                tg = r.get('targets')
                new[(s['key'], s['rb'])] = (r['status'], tg)
                if r.get('fixed'):
                    newfixed[(s['key'], s['rb'])] = r['fixed']
                elif r['status'] == 'range':
                    cv = self.copy_loop(s, r)
                    if cv:
                        newfixed[(s['key'], s['rb'])] = cv
                        r['notes'] = (r['notes'] + ';' if r['notes'] else '') + 'block copy from ROM (values known per address)'
            stable = new == self.prev_targets and newfixed == self.fixedvals
            self.fixedvals = newfixed
            self.prev_targets = new
            if stable:
                break
        self.passes_run = pno + 1

    def resolve_store(self, s, model):
        k, rb, aop, sz = s['key'], s['rb'], s['aop'], s['size']
        ins = s['ins']
        if (k, rb) in model:
            tg, vals, note = model[(k, rb)]
            r = dict(status='model', base=V.const(*tg) if len(tg) <= CAP else V(lo=min(tg), hi=max(tg)),
                     disp=0, targets=set(tg), tdesc=self._tdesc(set(tg)), why=note, value='table bytes', notes='')
            if vals:
                r['fixed'] = dict(vals)
            return r
        t = aop[0]
        reg = aop[1]
        disp = aop[2] if t in ('sidx', 'lidx') else 0
        P = pphys(reg, rb)
        if P in (0, 1):
            base = V.const(0)
        elif P == 0x20:
            base = self.sp_bound()
        else:
            base = self.val_before(k, P, 2, (), 0)
        value = self.value_desc(s)
        parts = None
        if P not in (0, 1, 0x20) and not base.is_const():
            # split by caller: each call site of the routine gives its own base set or range
            parts = self.split_by_caller(k, P)
        if parts is None:
            parts = [base]
        tg = set()
        statuses = set()
        whys = []
        wide = []
        notes = set()
        for v in parts:
            v2 = v.strip_loops() if v.loops else v
            notes |= v2.notes
            if v2.why is not None or v2.is_empty():
                whys.append(v2.why or 'no value')
                continue
            if v2.is_const():
                tg |= set(((x + disp) & 0xFFFF) for x in v2.c)
                if any(n.startswith('every value in ROM') for n in v2.notes):
                    statuses.add('superset')
                else:
                    statuses.add('exact-global' if any(n.startswith('global') for n in v2.notes) else 'exact')
            else:
                lo, hi = v2.lo + disp, v2.hi + disp
                if any(n.startswith('MONOTONE') for n in v2.notes):
                    lo, hi = max(lo, 0), min(hi + sz - 1, 0xFFFF)
                    tg |= set(range(lo, hi + 1))
                    statuses.add('bound')
                    continue
                if hi - lo > 0x4000:
                    whys.append('range wider than 16K: %s' % v2.desc())
                    wide.append((lo, hi + sz - 1))
                    continue
                tg |= set(x & 0xFFFF for x in range(lo, hi + 1))
                statuses.add('range')
        nt = ';'.join(sorted(notes))
        bdesc = join(parts).strip_loops().desc() if len(parts) > 1 else base.desc()
        if len(parts) > 1:
            nt = ('split over %d call sites; ' % len(parts)) + nt
        if whys:
            return dict(status='unresolved', base=base, bdesc=bdesc, disp=disp, targets=None,
                        tdesc=('within ' + ','.join('0x%04x..0x%04x' % w for w in wide)) if wide else '',
                        why='; '.join(dict.fromkeys(whys)), value=value, notes=nt, partial=tg, wide=wide)
        st = ('bound' if 'bound' in statuses else 'range' if 'range' in statuses else 'superset' if 'superset' in statuses
              else 'exact-global' if 'exact-global' in statuses else 'exact')
        if st == 'range':
            # a range target set already spans the access width
            tg = set(x for t0 in tg for x in [t0])
        return dict(status=st, base=base, bdesc=bdesc, disp=disp, targets=tg,
                    tdesc=self._rdesc(tg) if st in ('range', 'bound', 'superset') else self._tdesc(tg), why='', value=value, notes=nt)

    def copy_loop(self, s, r):
        """`ld Rv,[Rs++]` ... `st Rv,[Rd++]` in one loop, Rs in ROM: value of every target."""
        ins = s['ins']
        if ins.kind != 'st' or s['aop'][0] != 'inc' or r['base'] is None:
            return None
        k, rb, sz = s['key'], s['rb'], s['size']
        P = pphys(s['aop'][1], rb)
        vreg = phys(ins.b, sz, rb)
        # the single instruction before the store that loads Rv through an autoincrement pointer
        cands = [p for p, kd in self.preds.get(k, ()) if kd == 'ft']
        if len(cands) != 1:
            return None
        L = self.ins[cands[0]]
        if not (L.kind == 'ld' and L.alu == 'ld' and L.size == sz and L.aop[0] == 'inc' and phys(L.b, sz, rb) == vreg):
            return None
        S = pphys(L.aop[1], rb)
        bank = L.rombank if L.rombank is not None else self.data_bank
        # entry values of both pointers: exclude the loop by marking both autoincrement defs
        own_d = ('D', k, rb, P, 2, P, 2, ())
        own_s = ('D', cands[0], rb, S, 2, S, 2, ())
        d0 = self.entry_val([own_d, own_s], k, P, 2, (), 0).strip_loops()
        s0 = self.entry_val([own_d, own_s], cands[0], S, 2, (), 0).strip_loops()
        if not (d0.is_const() and s0.is_const() and len(d0.c) == 1 and len(s0.c) == 1):
            return None
        d0, s0 = list(d0.c)[0], list(s0.c)[0]
        out = {}
        for t in sorted(r['targets']):
            off = (t - d0) & 0xFFFF
            if off % sz:
                continue
            a = (s0 + off) & 0xFFFF
            if not self.is_rom(a, bank):
                return None
            out[t] = self.rom_val(a, sz, bank)
        return out

    def split_by_caller(self, k, P):
        owners = [e for e in self.owner.get(k, ()) if e in self.callers]
        if not owners or any(e in self.seedtag for e in self.owner.get(k, ())):
            return None
        sites = set()
        for e in owners:
            sites |= self.callers[e]
        if not sites or len(sites) > 48:
            return None
        vals = []
        for site in sorted(sites):
            vals.append(self.val_before(k, P, 2, (site,), 0))
        if any(v.why is not None for v in vals):
            return None
        return vals

    def sp_bound(self):
        sps = set()
        for k, ins in self.ins.items():
            if ins.kind == 'ld' and ins.alu == 'ld' and ins.size == 2 and ins.aop[0] == 'imm':
                for rb in rb_list(self.states.get(k, {0})):
                    if phys(ins.b, 2, rb) == 0x20:
                        sps.add(ins.aop[1])
        self.sp_values = sps
        if not sps:
            return V.unk('SP never loaded with an immediate')
        return V.unk('stack-relative: SP loaded with %s; frame below SP' % ','.join('0x%04x' % x for x in sorted(sps)))

    def value_desc(self, s):
        ins = s['ins']
        if ins.kind == 'pop':
            return 'popped word'
        if ins.kind == 'st':
            r = 'R%02x' % ins.b
            if ins.b == 0:
                return '0 (R0)'
            return r
        return ''

    def _rdesc(self, tg):
        xs = sorted(tg)
        runs = []
        for x in xs:
            if runs and x == runs[-1][1] + 1:
                runs[-1][1] = x
            else:
                runs.append([x, x])
        s = ','.join(('0x%04x..0x%04x' % (a, b)) if b > a else '0x%04x' % a for a, b in runs[:12])
        if len(runs) > 12:
            s += ',...(%d runs)' % len(runs)
        return s

    def _tdesc(self, tg):
        xs = sorted(tg)
        if not xs:
            return ''
        if len(xs) > 8 and xs[-1] - xs[0] + 1 == len(xs):
            return '0x%04x..0x%04x' % (xs[0], xs[-1])
        s = ','.join('0x%04x' % x for x in xs[:16])
        if len(xs) > 16:
            s += ',...(%d)' % len(xs)
        return s

    # -------------------------------------------------------------- stored value at a hit
    def stored_value(self, s):
        ins = s['ins']
        rb = s['rb']
        try:
            self.budget = 0
            self.deadline = time.time() + STORE_SECONDS
            if s['cls'] in ('bank', 'inc'):
                if ins.kind == 'alu2' and ins.alu in ('or', 'and') and ins.aop[0] == 'imm':
                    return '%s 0x%02x' % ('set bits' if ins.alu == 'or' else 'keep bits', ins.aop[1])
                v = self.def_value(s['key'], rb, s['addr'], s['size'], 'reg', (), 0)
                return v.desc() + ('' if v.why is None else ' (%s)' % v.why[:120])
            if ins.kind == 'st':
                v = self.val_before(s['key'], phys(ins.b, ins.size, rb), ins.size, (), 0)
                return v.desc() + ('' if v.why is None else ' (%s)' % v.why[:120])
        except RecursionError:
            return 'value: recursion limit'
        return ''

# ----------------------------------------------------------------------------------------------
# Output
# ----------------------------------------------------------------------------------------------

COLS = ['site', 'rb', 'bytes', 'text', 'class', 'form', 'size', 'base_reg', 'disp', 'status', 'base_values',
        'targets', 'reason', 'notes', 'stored', 'owners', 'hits', 'base_needed']


def run_image(name, args, targets):
    cfg = IMAGES[name]
    img = Image(name, cfg, args)
    img.walk()
    img.setup_analysis()
    img.collect()
    img.resolve_all()
    tset = set(targets)
    rows = []
    hits = []
    for s in img.stores:
        ins = s['ins']
        k, rb = s['key'], s['rb']
        rbs = ('%d?' % rb) if s['rbq'] else str(rb)
        hit = []
        base_reg = disp = base_values = tdesc = reason = notes = status = ''
        if s['cls'] in ('bank', 'inc'):
            tg = set(range(s['addr'], s['addr'] + s['size']))
            status = 'exact'
            tdesc = img._tdesc(tg)
            hit = sorted(tg & tset)
        elif s['cls'] == 'stack':
            status = 'stack'
            tdesc = 'below SP'
        else:
            r = s['res']
            aop = s['aop']
            base_reg = 'R%02x' % aop[1]
            disp = ('%d' % r['disp']) if aop[0] == 'sidx' else ('0x%04x' % r['disp'] if aop[0] == 'lidx' else '0')
            status = r['status']
            base_values = r.get('bdesc') or (r['base'].desc() if r['base'] is not None else '')
            tdesc = r['tdesc']
            reason = r['why']
            notes = r.get('notes', '')
            if r['targets'] is not None:
                hit = sorted(set((x & 0xFFFF) for t in r['targets'] for x in range(t, t + s['size'])) & tset)
            elif status == 'unresolved':
                # a proven but wide bound: report targets inside it (no wrap)
                hit = sorted(t for t in tset for (lo, hi) in r.get('wide', []) if lo <= t <= hi)
                if hit:
                    status = 'unresolved-wide'
        owners = ','.join(sorted(kstr(e) for e in img.owner.get(k, ()))[:6])
        need = ''
        if s['cls'] in ('ptr', 'stack-rel') and status == 'unresolved':
            # the base value that would make this store touch each target
            d0 = s['res']['disp']
            need = ','.join('0x%04x' % ((t - i - d0) & 0xFFFF) for t in sorted(tset) for i in range(s['size']))
        row = dict(site=kstr(k), rb=rbs, bytes=','.join('%02x' % b for b in ins.bys), text=ins.text, **{'class': s['cls']},
                   form=s['form'], size=str(s['size']), base_reg=base_reg, disp=disp, status=status,
                   base_values=base_values, targets=tdesc, reason=reason, notes=notes, stored='', owners=owners,
                   hits=','.join('0x%04x' % h for h in hit), base_needed=need)
        if hit:
            fv = img.fixedvals.get((k, rb))
            if fv and any(h in fv for h in hit):
                row['stored'] = 'fixed: ' + ','.join('[0x%04x]=0x%02x' % (h, fv[h]) for h in hit if h in fv)
            else:
                row['stored'] = img.stored_value(s)
            hits.append(row)
        rows.append(row)
    os.makedirs(args.out, exist_ok=True)
    path = os.path.join(args.out, '%s.ptrstores.tsv' % name)
    with open(path, 'w') as f:
        f.write('# %s (%s) %s; targets %s; generated by tools/ptrstores.py\n' % (
            name, cfg['family'], cfg['file'], ','.join('0x%04x' % t for t in targets)))
        f.write('\t'.join(COLS) + '\n')
        for r in rows:
            f.write('\t'.join(str(r[c]).replace('\t', ' ') for c in COLS) + '\n')
    # coverage
    c = Counter()
    for s in img.stores:
        if s['cls'] in ('ptr', 'abs', 'stack-rel'):
            c[(s['cls'], s['res']['status'])] += 1
        else:
            c[(s['cls'], '')] += 1
    insn_banks = Counter(k[0] for k in img.states)
    summary = dict(image=name, tsv=path, instructions=len(img.states), by_bank=dict(insn_banks),
                   stops=Counter(r for _, r in img.stops).most_common(8), passes=img.passes_run,
                   counts={'%s/%s' % kk: v for kk, v in sorted(c.items())},
                   sp_values=sorted('0x%04x' % x for x in getattr(img, 'sp_values', set())),
                   hits=hits)
    # unresolved ptr stores: distinct sites and possible-reach bounds
    unres = [s for s in img.stores if s['cls'] in ('ptr', 'abs', 'stack-rel') and s['res']['status'] == 'unresolved']
    summary['unresolved_sites'] = len(set(s['key'] for s in unres))
    summary['unresolved_reasons'] = Counter(_reason_class(s['res']['why']) for s in unres).most_common(12)
    img.D.save()
    return img, summary


def _reason_class(w):
    w = w or ''
    for key in ('stack-relative', 'popped', 'SFR', 'load through unresolved', 'no writer', 'loop-carried', 'search limit',
                'depth limit', 'sign-extended', 'byte write', 'load from RAM range', 'entry', 'call depth', 'mul', 'norm',
                'part of', 'wrap'):
        if key in w:
            return key
    return w[:40]


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('images', nargs='*', default=list(IMAGES))
    ap.add_argument('--targets', default=None, help='comma-separated hex byte addresses')
    ap.add_argument('--out', default=os.path.join(HERE, 'out'))
    ap.add_argument('--cache', default=os.path.join(tempfile.gettempdir(), 'ptrstores-cache'))
    ap.add_argument('--dis', default=DEF_DIS)
    ap.add_argument('--rom-root', default=DEF_ROMS)
    ap.add_argument('--json', default=None, help='also write the summary as JSON here')
    args = ap.parse_args()
    sys.setrecursionlimit(20000)
    allsum = []
    for name in args.images:
        targets = [int(x, 16) for x in args.targets.split(',')] if args.targets else DEFAULT_TARGETS[name]
        img, sm = run_image(name, args, targets)
        allsum.append(sm)
        print('== %s: %d instructions %s, passes %d, SP immediates %s' % (
            name, sm['instructions'], sm['by_bank'], sm['passes'], sm['sp_values']))
        print('   walk stops:', sm['stops'])
        print('   stores:', sm['counts'])
        print('   unresolved ptr sites: %d; reasons %s' % (sm['unresolved_sites'], sm['unresolved_reasons']))
        print('   rows that can reach %s:' % ','.join('0x%04x' % t for t in targets))
        for h in sm['hits']:
            print('     %s rb%s %-26s %-6s %-11s targets=%s stored=%s %s' % (
                h['site'], h['rb'], h['text'], h['class'], h['status'], h['targets'][:60], h['stored'][:60], h['reason'][:80]))
        print('   listing:', sm['tsv'])
    if args.json:
        with open(args.json, 'w') as f:
            json.dump(allsum, f, indent=1, default=str)


if __name__ == '__main__':
    main()
