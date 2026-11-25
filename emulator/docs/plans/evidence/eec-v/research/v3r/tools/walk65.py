"""Static walk of an 8065 image, as V3b's identity walk is planned to do it (build-plan V3b):
reset 8:2000, the 40 vector words 0x2010 + 2p of every bank, ROMBANK transfers, pushed code
addresses, push-and-RET dispatch tables, and inline arguments measured per call site by the
sb65 sandbox (identity.rs `call_arguments` style). Nothing here runs the strategy.

Candidates (vectors, pushed addresses, table entries) are walked on their own and accepted only
if everything they reach decodes legally inside 0x2000-0xFFFF, never starts inside another
instruction, an inline argument or a vector word, and does not start in fill. This is a model of
the planned walk, not the walk itself: V3b's own adjacency rule and sandbox may reach more or
less (said in key-census.md).

walk(img, extra=()) -> Walk with: ins {(b,a): Ins}, inline {(b,a): k}, bytes set, stats.
"""
import os
import sys
from collections import Counter, defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from dec65 import decode  # noqa: E402
from sb65 import SB  # noqa: E402

FLOW_END = ('ret', 'retei', 'sjmp', 'jump')


class Walk:
    def __init__(self, img):
        self.img = img
        self.banked = len(img.banks) > 1
        self.ins = {}            # (b, a) -> Ins
        self.owner = {}          # (b, byte addr) -> ('ins', start) | ('arg', site) | ('vec', b)
        self.inline = {}         # (b, call site) -> k
        self.inline_how = {}     # (b, call site) -> 'ret' | 'slot' | 'up' | 'unresolved:<why>'
        self.callee_cache = {}   # (cb, callee, caller bank) -> result when site-independent
        self.callees = defaultdict(Counter)   # (cb, callee) -> Counter of k over sites
        self.tables = []         # (bank_of_table, base, entries accepted, site)
        self.rejected = []       # (kind, (b, a), reason)
        self.pending = []
        self.ram_targets = Counter()
        self.unres = []
        self.vectors = {}        # (b, p) -> target

    # --- helpers ---
    def dec(self, b, a):
        buf = self.img.banks.get(b)
        if buf is None:
            return None
        return decode(lambda x: buf[x & 0xFFFF], a)

    def is_fill(self, b, a):
        buf = self.img.banks.get(b)
        if buf is None:
            return True
        w = bytes(buf[a:a + 6])
        return w in (b'\xff' * 6, b'\x00' * 6) or len(set(w)) == 1

    def sandbox(self, cb, callee, b, site, ln):
        key = (cb, callee, b)
        if key in self.callee_cache:
            return self.callee_cache[key]
        sb = SB(self.img, self.banked)
        r = sb.run_call(cb, callee, b, (site + ln) & 0xFFFF, limit=4000)
        if r[0] == 'unresolved' and r[1] == 'step limit' and not sb.slot_read:
            r = ('ret', 0)       # never looked at its return address
        if not sb.slot_read and not sb.args_read:
            self.callee_cache[key] = r
        return r

    def shared_tail(self, b, a, o, new_ins):
        """Entering one or two bytes into a prefixed instruction (FE: the unsigned form, identity.rs
        HOG0 0x9248/0x9249; 10 nn: the instruction without ROMBANK) gives the same tail."""
        if o[0] != 'ins':
            return False
        s0 = o[1]
        prev = self.ins.get((b, s0)) or new_ins.get((b, s0))
        if prev is None:
            return False
        bys = [self.img.byte(b, s0 + i) for i in range(prev.len)]
        if not ((bys[0] == 0xFE and a == s0 + 1) or (bys[0] == 0x10 and a in (s0 + 2, s0 + 3))):
            return False
        ins = self.dec(b, a)
        return ins.kind != 'ill' and a + ins.len == s0 + prev.len

    # --- the trial walk of one candidate ---
    def trial(self, b0, a0):
        """Walk from (b0, a0) without committing. Returns (ok, reason, new_ins, new_owner, new_inline, pushes, tables)."""
        new_ins, new_owner, new_inline, how = {}, {}, {}, {}
        pushes, tabs = [], []
        stack = [(b0, a0)]
        hist = {}
        while stack:
            b, a = stack.pop()
            while True:
                if a < 0x2000:
                    self.ram_targets[(b, a)] += 1
                    break
                k = (b, a)
                if k in self.ins or k in new_ins:
                    break
                o = self.owner.get(k) or new_owner.get(k)
                if o is not None and not self.shared_tail(b, a, o, new_ins):
                    return (False, 'starts inside %s at %x:%04x' % (o[0], b, a)) + (None,) * 5
                if o is not None:
                    break       # the same instruction without its prefix: joins reached code
                if b not in self.img.banks:
                    return (False, 'bank %x not in image' % b) + (None,) * 5
                if self.is_fill(b, a):
                    if (b, a) == (b0, a0):
                        return (False, 'fill at %x:%04x' % (b, a)) + (None,) * 5
                    break
                ins = self.dec(b, a)
                if ins.kind == 'ill':
                    return (False, 'illegal opcode at %x:%04x' % (b, a)) + (None,) * 5
                if a + ins.len > 0x10000:
                    return (False, 'runs off the bank at %x:%04x' % (b, a)) + (None,) * 5
                for i in range(ins.len):
                    kk = (b, a + i)
                    if kk in self.owner or kk in new_owner:
                        o = self.owner.get(kk) or new_owner.get(kk)
                        return (False, 'overlaps %s at %x:%04x' % (o[0], b, a + i)) + (None,) * 5
                new_ins[k] = ins
                for i in range(ins.len):
                    new_owner[(b, a + i)] = ('ins', a)
                h = hist.get((b, a), [])
                kind = ins.kind
                nxt = a + ins.len
                tb = ins.rombank if ins.rombank is not None else b
                if kind in ('sjmp', 'jump'):
                    stack.append((tb, ins.target))
                    break
                if kind in ('ret', 'retei'):
                    break
                if kind in ('jcc', 'jbit', 'djnz'):
                    stack.append((tb, ins.target))
                elif kind == 'skip':
                    # SKIP continues at its address + 2 only; a + 1 is code only if reached otherwise
                    stack.append((b, a + 2))
                    break
                elif kind in ('call', 'scall'):
                    if ins.target < 0x2000:
                        self.ram_targets[(tb, ins.target)] += 1
                        r = ('ret', 0)
                    else:
                        stack.append((tb, ins.target))
                        r = self.sandbox(tb, ins.target, b, a, ins.len)
                    if r[0] in ('ret', 'slot'):
                        kk = r[1]
                        if kk:
                            new_inline[(b, a)] = kk
                            for i in range(kk):
                                if (b, nxt + i) in self.owner or (b, nxt + i) in new_owner:
                                    return (False, 'inline bytes overlap at %x:%04x' % (b, nxt + i)) + (None,) * 5
                                new_owner[(b, nxt + i)] = ('arg', a)
                        how[(b, a)] = (r[0], tb, ins.target, kk)
                        nxt = nxt + kk
                    elif r[0] == 'up':
                        how[(b, a)] = ('up', tb, ins.target, None)
                        break
                    else:
                        # the sandbox could not decide: take 0 argument bytes and go on, marked
                        how[(b, a)] = ('unresolved:' + r[1], tb, ins.target, None)
                elif kind == 'ld' and ins.alu == 'ld' and ins.size == 2 and ins.b == 0x22 \
                        and ins.a[0] == 'imm' and 0x2000 <= ins.a[1] < 0xFFF0:
                    # ASP loaded with a ROM address: a task list that RETALT/RETEIALT pops
                    # (RZASA 8:3028 ldw R22,a990), read in the stack bank (R11 high nibble = 1)
                    tabs.append(('asp', b, a, ins.a[1]))
                elif kind == 'push':
                    op = ins.a
                    if op[0] == 'imm' and 0x2000 <= op[1] < 0xFFF0:
                        pushes.append((b, op[1], a))
                    elif op[0] in ('lidx', 'ind', 'sidx'):
                        tabs.append((b, a, ins, list(h)))
                # straight-line history for table bases (last 12 instructions)
                hh = (h + [ins])[-12:]
                hist[(b, nxt)] = hh
                a = nxt
        return (True, '', new_ins, new_owner, new_inline, (pushes, tabs), how)

    def commit(self, res):
        _, _, ni, no, nl, (pushes, tabs), how = res
        self.ins.update(ni)
        self.owner.update(no)
        self.inline.update(nl)
        for site, (h, cb, callee, kk) in how.items():
            self.inline_how[site] = h
            self.callees[(cb, callee)][kk if h in ('ret', 'slot') else h] += 1
            if h.startswith('unresolved'):
                self.unres.append((site, cb, callee, h))
        for (b, v, site) in pushes:
            self.pending.append(('push', b, v, site))
        for t in tabs:
            if t[0] == 'asp':
                _, b, site, base = t
                sbank = 1 if self.banked and 1 in self.img.banks else b
                self.pending.append(('table', sbank, base, (b, site)))
            else:
                self.table_scan(*t)

    def try_entry(self, kind, b, a, site=None):
        if (b, a) in self.ins:
            return True
        res = self.trial(b, a)
        if res[0]:
            self.commit(res)
            return True
        self.rejected.append((kind, (b, a), res[1], site))
        return False

    def table_scan(self, b, site, ins, hist):
        """push [table + index]; ret: read code words from the table (identity.rs rule 2)."""
        op = ins.a
        base = None
        # need a RET within the next 12 instructions in straight line
        ok = False
        front = [(site + ins.len, 0)]
        seen = set()
        while front and not ok:
            a, d = front.pop()
            if d >= 12 or a in seen or a < 0x2000:
                continue
            seen.add(a)
            nx = self.dec(b, a)
            if nx is None or nx.kind == 'ill' or nx.rombank is not None:
                continue
            if nx.kind in ('ret', 'retei'):
                ok = True
            elif nx.kind in ('sjmp', 'jump'):
                front.append((nx.target, d + 1))
            elif nx.kind in ('jcc', 'jbit', 'djnz'):
                front.append((nx.target, d + 1))
                front.append((a + nx.len, d + 1))
            elif nx.kind in ('call', 'scall', 'push', 'pushp'):
                continue
            else:
                front.append((a + nx.len, d + 1))
        if not ok:
            return
        if op[0] == 'lidx':
            base = op[2]
        else:
            reg = op[1]
            for h in reversed(hist):
                if h.kind == 'ld' and h.alu == 'ld' and h.size == 2 and h.b == reg and h.a[0] == 'imm':
                    base = h.a[1]
                    break
                if h.kind == 'alu2' and h.alu == 'add' and h.size == 2 and h.b == reg and h.a[0] == 'imm':
                    base = h.a[1]
                    break
                if h.kind == 'alu3' and h.alu == 'add' and h.size == 2 and h.d == reg and h.a[0] == 'imm':
                    base = h.a[1]
                    break
            if base is None:
                return
            if op[0] == 'sidx':
                base = (base + op[2]) & 0xFFFF
        if base < 0x2000:
            return
        tbank = ins.rombank if ins.rombank is not None else (1 if self.banked and 1 in self.img.banks else b)
        self.pending.append(('table', tbank, base, (b, site)))

    def run_table(self, tbank, base, b, site):
        misses = 0
        n = 0
        acc = 0
        a = base
        while misses < 8 and a < 0xFFFE and n < 256:
            w = self.img.word(tbank, a)
            n += 1
            if 0x2000 <= w < 0xFFF0 and self.try_entry('table', b, w, site=(tbank, a)):
                misses = 0
                acc += 1
            else:
                misses += 1
            a += 2
        self.tables.append((tbank, base, acc, site))

    def run(self, extra=()):
        im = self.img
        # vector words are program (hashed), never code
        for b in sorted(im.banks):
            for p in range(40):
                for i in range(2):
                    self.owner[(b, 0x2010 + 2 * p + i)] = ('vec', b)
        self.try_entry('reset', 8, 0x2000)
        for b in sorted(im.banks):
            for p in range(40):
                t = im.word(b, 0x2010 + 2 * p)
                self.vectors[(b, p)] = t
                if 0x2000 <= t < 0xFFF0:
                    self.try_entry('vector', b, t, site=p)
        for (b, a) in extra:
            self.try_entry('extra', b, a)
        guard = 0
        while self.pending and guard < 100000:
            guard += 1
            item = self.pending.pop(0)
            if item[0] == 'push':
                _, b, v, site = item
                self.try_entry('push', b, v, site=site)
            else:
                _, tbank, base, (b, site) = item
                self.run_table(tbank, base, b, site)
        return self

    # --- results ---
    def program_bytes(self):
        """{(b, a): byte} of every walked instruction, inline argument and vector word."""
        out = {}
        for (b, a), ins in self.ins.items():
            for i in range(ins.len):
                out[(b, a + i)] = self.img.byte(b, a + i)
        for (b, site), k in self.inline.items():
            ins = self.ins[(b, site)]
            for i in range(k):
                x = site + ins.len + i
                out[(b, x)] = self.img.byte(b, x)
        for b in self.img.banks:
            for x in range(0x2010, 0x2060):
                out[(b, x)] = self.img.byte(b, x)
        return out

    def stats(self):
        per = Counter(b for (b, a) in self.ins)
        return dict(instructions=len(self.ins), per_bank=dict(sorted(per.items())),
                    inline_sites=len(self.inline), unresolved=len(self.unres),
                    rejected=len(self.rejected), tables=len(self.tables))
