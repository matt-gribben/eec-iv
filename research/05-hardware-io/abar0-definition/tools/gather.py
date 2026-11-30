"""Gather EXIT's lookups (census + session details) into one JSON: gather.json."""
import json, sys
sys.path.insert(0, "/private/tmp/claude-501/-Users-matthew-Development-Personal-eec-iv/9eef4ac9-8f5e-4fcf-9294-4bc03a72c9f9/scratchpad")
import hx
P = "/Users/matthew/Development/Personal/eec-iv/.claude/worktrees/agent-a42538b524852347a/research/05-hardware-io/abar0-definition/probes/"
S = "/private/tmp/claude-501/-Users-matthew-Development-Personal-eec-iv/9eef4ac9-8f5e-4fcf-9294-4bc03a72c9f9/scratchpad/"
cen = json.loads(open(P + "d1-census.out").read().splitlines()[-1])
sess = {}
axes = {}
for l in open(P + "d2-drive.out"):
    d = json.loads(l)
    if d.get("cmd") == "undefined":
        for u in d["lookups"]:
            sess[(u["kind"], "1:0x%04X" % int(u["addr"], 16))] = u
    if d.get("cmd") == "axis" and d.get("ok"):
        axes[d["addr"]] = d
INLINE = {0x27AE, 0x27B4, 0x27B9, 0x27BE, 0x2811, 0x2817, 0x281C, 0x2821}
def rd8(b, a): return hx.rd(b, a, 1)[0]
def rdw(b, a):
    x = hx.rd(b, a, 2); return x[0] | x[1] << 8
def inline_of(site):
    """site 'b:0xAAAA' of a call; returns (target, curve word, input addr) when the call is an inline stub call."""
    b, a = site.split(":"); b = int(b); a = int(a, 16)
    op = rd8(b, a)
    if op == 0xEF:
        rel = rdw(b, a + 1); tgt = (a + 3 + rel) & 0xFFFF; n = a + 3
    elif op & 0xF8 == 0x28:
        rel = ((op & 7) << 8) | rd8(b, a + 1)
        if rel & 0x400: rel -= 0x800
        tgt = (a + 2 + rel) & 0xFFFF; n = a + 2
    elif op == 0x10 and rd8(b, a + 2) == 0xEF:  # rombank n; call
        rel = rdw(b, a + 3); tgt = (a + 5 + rel) & 0xFFFF; n = a + 5
    else:
        return None
    if tgt in INLINE:
        return (tgt, rdw(b, n), rdw(b, n + 2))
    return (tgt, None, None)
def ret_to_call(ret):
    """a return address 'b:0xAAAA' -> the call site: try 3+4 (inline), 3, 2."""
    b, a = ret.split(":"); b = int(b); a = int(a, 16)
    for back in (7, 6, 3, 2, 5, 9):
        s = "%d:0x%04X" % (b, a - back)
        r = inline_of(s)
        if r:
            t, w, i = r
            n = (a - back) + (3 if rd8(b, a - back) == 0xEF else 5 if rd8(b, a - back) == 0x10 else 2)
            if w is not None and n + 4 == a:
                return s, r
            if w is None and n == a:
                return s, r
    return None, None
out = []
for r in cen["rows"]:
    if r["addr"] is None:
        out.append({"addr": None, "kind": r["kind"], "read": False, "call_sites": r["call_sites"], "region": r["region"]})
        continue
    e = {"addr": r["addr"], "kind": r["kind"], "read": r["read"], "conditions": r["conditions"], "region": r["region"],
         "stubs": r["stubs"], "dims": r["dims"], "count": r["count"], "returns": r["returns"], "call_sites": list(r["call_sites"])}
    s = sess.get((r["kind"], r["addr"]))
    if s:
        det = s.get("details") or {}
        e["sess"] = {k: det.get(k) for k in ("cols", "rows_seen", "word", "x_signed", "y_signed", "input", "points", "cells", "count")}
        e["returns"] = sorted(set(e["returns"]) | set(s.get("returns") or []))
    sites = set(e["call_sites"])
    inl = []
    for ret in e["returns"]:
        if ":" not in ret:
            continue
        site, info = ret_to_call(ret)
        if site:
            sites.add(site)
            if info and info[1] is not None:
                inl.append((site, "0x%04X" % info[0], "0x%04X" % info[1], "0x%04X" % info[2]))
    for site in list(sites):
        info = inline_of(site)
        if info and info[1] is not None:
            inl.append((site, "0x%04X" % info[0], "0x%04X" % info[1], "0x%04X" % info[2]))
    e["call_sites"] = sorted(sites)
    e["inline"] = sorted(set(inl))
    if r["addr"] in axes:
        e["axis"] = axes[r["addr"]]
    out.append(e)
json.dump(out, open(S + "gather.json", "w"), indent=0)
for e in out:
    if e["addr"] is None:
        print("NOADDR", e["kind"], e["call_sites"]); continue
    s = e.get("sess") or {}
    print(e["addr"], e["kind"][0], e["read"], e["stubs"], "in=", s.get("input"), s.get("x_signed"), s.get("y_signed"), "w=", s.get("word"), "inl=", [(i[0], i[3]) for i in e["inline"]][:3], "sites", e["call_sites"][:3])
