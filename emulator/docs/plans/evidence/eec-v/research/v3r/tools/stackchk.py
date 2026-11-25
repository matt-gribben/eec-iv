"""Static stack-discipline check of the call sites the sandbox left unresolved.

For a callee it explores every path (bank, pc, depth on SP, depth on ASP) from its entry,
following fall-through, both arms of conditional and bit jumps and djnz, sjmp/jump, SKIP (+2),
and nested calls (checked the same way, recursively, with the inline length the walk measured at
that nested site when there is one). It records:
  ret0      a RET (on the call's own stack) at depth 0: returns to the caller, past 0 bytes
  pop_slot  a POP/POPP that takes the return address (depth below 0): an argument reader
  ret_deep  a RET at depth > 0: returns through a pushed value (a computed jump)
  sp_op     an operand naming SP or ASP (0x20-0x23): reads or moves the stack directly
  retei     a RETEI
  ill       an illegal opcode or a run into fill / RAM
  nested?   a nested callee whose own result is not clean
  cap       the state cap was hit
A callee whose only outcomes are ret0 (and paths that loop forever) takes 0 inline bytes and
returns to the caller: FACT, because every path was enumerated from the bytes (no register
values are assumed; both arms of every branch are taken).

Usage: python3 -I stackchk.py [member ...]   (reads out/walks/*.pkl; writes out/unresolved.tsv)
"""
import glob
import os
import pickle
import subprocess
import sys
from collections import Counter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Image, DIS, short  # noqa: E402
from dec65 import decode, takes_alt  # noqa: E402

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'out')
SPREGS = {0x20, 0x21, 0x22, 0x23}


def regs_of(ins):
    """Registers an instruction names that can be SP/ASP. A word-direct odd register (0x21,
    0x23) is the odd bank of the pair (HWREF Table 6-6; cpu65.rs rmap, C4): RAM 0x0121/0x0123
    with RB 0, not the stack pointer, so it is left out."""
    out = []
    word = (ins.size or 0) >= 2
    f = ins.a
    if isinstance(f, tuple) and f[0] != 'imm':
        if f[0] == 'dir':
            if not (word and f[1] & 1):
                out.append(f[1])
        else:
            out.append(f[1])          # pointer or index: [R20], [R20+d]
    for f in (ins.b, ins.d, ins.reg):
        if isinstance(f, int) and not (word and f & 1):
            out.append(f)
    return out


class Checker:
    def __init__(self, img, rec):
        self.img, self.rec = img, rec
        self.memo = {}
        self.assume = None      # (reg, bit): a flag bit the caller set just before the call

    def dec(self, b, a):
        buf = self.img.banks.get(b)
        if buf is None:
            return None
        return decode(lambda x: buf[x & 0xFFFF], a)

    def check(self, b0, a0, alt_call=False, depth=0):
        key = (b0, a0, alt_call, self.assume)
        if key in self.memo:
            return self.memo[key]
        if depth > 60:
            return Counter({'nested-deep': 1})   # not memoised
        self.memo[key] = Counter({'recursive': 1})
        out = Counter()
        seen = set()
        stack = [(b0, a0, 0, 0)]
        while stack:
            if len(seen) > 40000:
                out['cap'] += 1
                break
            st = stack.pop()
            if st in seen:
                continue
            seen.add(st)
            b, a, ds, da = st
            if a < 0x2000:
                out['ill'] += 1
                continue
            ins = self.dec(b, a)
            if ins is None or ins.kind == 'ill' or a + ins.len > 0x10000:
                out['ill'] += 1
                continue
            buf = self.img.banks[b]
            if bytes(buf[a:a + 4]) == b'\xff\xff\xff\xff':
                out['ill'] += 1
                continue
            if any(r in SPREGS for r in regs_of(ins)):
                out['sp_op'] += 1
            alt = takes_alt(ins.op) and bool(ins.alt)
            mine = (da if alt else ds) if True else 0
            k = ins.kind
            nxt = a + ins.len
            tb = ins.rombank if ins.rombank is not None else b

            def go(bb, aa, s=ds, t=da):
                stack.append((bb, aa & 0xFFFF, s, t))
            if k in ('push', 'pushp'):
                if alt:
                    go(b, nxt, ds, da + 1)
                else:
                    go(b, nxt, ds + 1, da)
            elif k in ('pop', 'popp'):
                s, t = (ds, da - 1) if alt else (ds - 1, da)
                own = t if alt_call else s
                if own < 0 and k == 'pop':
                    out['pop_slot'] += 1      # the return address (or above) into a register
                    continue
                if own < 0:
                    out['popp_exit'] += 1     # POPP takes the slot: the frame is abandoned
                go(b, nxt, s, t)
            elif k == 'ret':
                own = da if alt else ds
                if (alt == alt_call) and own == 0:
                    out['ret0'] += 1
                elif own < 0:
                    out['ret_up'] += 1        # returns past the caller (frame abandoned)
                elif own == 0:
                    out['ret_other_stack'] += 1
                else:
                    out['ret_deep'] += 1
            elif k == 'retei':
                own = da if alt else ds
                if (alt == alt_call) and own == 0:
                    out['ret0'] += 1          # RETEI pops PC as RET does, then sets I (cpu65.rs)
                    out['retei0'] += 1
                else:
                    out['retei'] += 1
            elif k in ('sjmp', 'jump'):
                go(tb, ins.target)
            elif k == 'jbit' and self.assume is not None and (ins.reg, ins.bit) == self.assume:
                # the flag the caller set is still set: only the arm for 'set' is taken
                if ins.set:
                    go(tb, ins.target)
                else:
                    go(b, nxt)
            elif k in ('jcc', 'jbit', 'djnz'):
                go(tb, ins.target)
                go(b, nxt)
            elif k == 'skip':
                go(b, a + 2)
            elif k in ('call', 'scall'):
                if ins.target < 0x2000:
                    out['call_ram'] += 1
                    continue
                kk = self.rec['inline'].get((b, a))
                sub = self.check(tb, ins.target, alt, depth + 1)
                bad = {x for x in sub if x not in ('ret0', 'retei0', 'recursive', 'nested_inline_known', 'popp_exit', 'retei', 'ret_up')}
                if 'ret0' in sub or 'recursive' in sub:
                    go(b, nxt + (kk or 0))
                if kk:
                    out['nested_inline_known'] += 1
                if bad and not kk:
                    out['nested?'] += 1
                    out['n@%x:%04x' % (tb, ins.target)] += 1
            else:
                go(b, nxt)
        self.memo[key] = out
        return out


def first(path, b, a, n=3):
    o = subprocess.run([DIS, path, '%x:%x' % (b, a), str(n)], capture_output=True, text=True).stdout.splitlines()[1:]
    return ' ; '.join(' '.join(x.split()[2:]) for x in o)


def main():
    want = sys.argv[1:]
    rows = []
    for p in sorted(glob.glob(os.path.join(OUT, 'walks', '*.pkl'))):
        with open(p, 'rb') as f:
            r = pickle.load(f)
        if want and not any(w in r['member'] for w in want):
            continue
        if not r['unres']:
            continue
        img = Image(r['group'], r['member'], r['path'])
        ck = Checker(img, r)
        for (site, cb, callee, how) in r['unres']:
            b, a = site
            ins = r['ins'][(b, a)]
            alt = False
            d = ck.dec(b, a)
            if d is not None:
                alt = takes_alt(d.op) and bool(d.alt)
            flag = None
            starts = [k for k in r['ins'] if k[0] == b and a - 24 <= k[1] < a]
            for (bb, aa) in sorted(starts, key=lambda k: k[1]):
                dd = ck.dec(bb, aa)
                if dd is not None and dd.kind == 'alu2' and dd.alu == 'or' and dd.size == 1 and \
                        isinstance(dd.a, tuple) and dd.a[0] == 'imm' and dd.a[1] and dd.a[1] & (dd.a[1] - 1) == 0:
                    flag = (dd.b, dd.a[1].bit_length() - 1)

            def verdict_of(res):
                clean = set(res) <= {'ret0', 'retei0', 'recursive', 'nested_inline_known'}
                exits = set(res) <= {'ret0', 'retei0', 'recursive', 'nested_inline_known', 'popp_exit', 'retei', 'ret_up', 'ill'} | {x for x in res if x.startswith('n@')}
                if clean and res.get('ret0'):
                    return 'returns, 0 bytes'
                if exits and res.get('ret0'):
                    return 'returns, 0 bytes; other paths leave the frame (POPP/RETEI)'
                if not res.get('ret0') and not res.get('pop_slot') and not res.get('ret_deep') and set(res) <= {'ill', 'recursive', 'cap', 'nested_inline_known'}:
                    return 'never returns (every path ends in fill, RAM or illegal)'
                return 'needs hand trace'
            ck.assume = None
            res = ck.check(cb, callee, alt)
            verdict = verdict_of(res)
            vflag = ''
            if flag is not None:
                ck.assume = flag
                vflag = 'R%02x.%d set: %s' % (flag + (verdict_of(ck.check(cb, callee, alt)),))
                ck.assume = None
            rows.append((r['group'], short(r['member']), '%x:%04x' % (b, a), '%x:%04x' % (cb, callee), how,
                         ' '.join('%s=%d' % kv for kv in sorted(res.items())), verdict, vflag,
                         first(r['path'], cb, callee)))
    with open(os.path.join(OUT, 'unresolved.tsv'), 'w') as f:
        f.write('family\timage\tsite\tcallee\tsandbox_reason\tpaths\tverdict\twith_the_flag_the_caller_set\tcallee_first_instructions\n')
        for row in rows:
            f.write('\t'.join(row) + '\n')
    print(Counter((r[0], r[6]) for r in rows))


if __name__ == '__main__':
    main()
