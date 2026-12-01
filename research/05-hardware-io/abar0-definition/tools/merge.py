#!/usr/bin/env python3
"""merge.py: merge ledger fragments (trace/*.toml) into a copy of ABAR0's ledger.

    python3 merge.py <ledger.toml> <out.toml> <fragment.toml>...

A fragment holds whole ledger entries (`[kind.id]` and its keys, up to the next header). An entry
whose header the ledger already has replaces that entry; a new one goes after the last entry of
its kind (or before `[signals]` when the ledger has none of that kind). `[signals]` and the other
profile sections are not taken from fragments. Two fragments defining the same `[kind.id]` with
different text, or two entries at one address (a `[scalar]`/`[flag]`/`[ram]` address and bit), are
reported and the first is kept. A fragment line `#! drop <kind>.<id>` removes that entry from the
result (an entry another fragment replaces under a new id). Prints a summary; exit 1 on a clash.
"""
import re, sys

KINDS = ("axis", "table", "function", "scalar", "flag", "ram", "relation")
HDR = re.compile(r"^\[([a-z_]+)\.([A-Za-z0-9_]+)\]\s*$")


def blocks(text):
    """[(header or None, kind, id, lines)] in file order; text before the first header is header None."""
    out, cur = [], [None, None, None, []]
    for line in text.splitlines():
        m = HDR.match(line) if line.startswith("[") else None
        if line.startswith("[") and (m or re.match(r"^\[[A-Za-z_.]+\]\s*$", line)):
            out.append(tuple(cur))
            cur = [line.strip(), m.group(1) if m else line.strip()[1:-1], m.group(2) if m else None, [line]]
        else:
            cur[3].append(line)
    out.append(tuple(cur))
    return out


def strip_trailing(lines):
    lines = list(lines)
    while lines and (not lines[-1].strip()):
        lines.pop()
    return lines


def key_of(kind, lines):
    """The address identity of a scalar, flag or ram entry: (kind group, addr, bit)."""
    text = "\n".join(lines)
    a = re.search(r'^addr\s*=\s*"([^"]+)"', text, re.M)
    if not a or kind not in ("scalar", "flag", "ram"):
        return None
    b = re.search(r"^bit\s*=\s*(\d+)", text, re.M)
    addr = a.group(1).upper().replace("0X", "0x")
    return ("ram" if kind == "ram" else "cal", addr, b.group(1) if b else None)


def main():
    if len(sys.argv) < 4:
        print(__doc__)
        sys.exit(2)
    base = open(sys.argv[1], encoding="utf-8").read()
    bl = blocks(base)
    index = {(k, i): n for n, (_, k, i, _) in enumerate(bl) if i}
    addr_owner = {}
    for _, k, i, lines in bl:
        if i:
            ak = key_of(k, lines)
            if ak:
                addr_owner[ak] = f"{k}.{i}"
    clashes, replaced, added = [], 0, []
    seen = {}
    for frag in sys.argv[3:]:
        for hdr, k, i, lines in blocks(open(frag, encoding="utf-8").read()):
            if not i:
                continue
            if k not in KINDS:
                clashes.append(f"{frag}: [{k}.{i}] is not an entry kind a fragment may hold")
                continue
            lines = strip_trailing(lines)
            body = "\n".join(lines)
            if (k, i) in seen and seen[(k, i)][1] != body:
                clashes.append(f"{frag}: [{k}.{i}] also in {seen[(k, i)][0]} with other text; kept the first")
                continue
            seen[(k, i)] = (frag, body)
            ak = key_of(k, lines)
            if ak and ak in addr_owner and addr_owner[ak] != f"{k}.{i}":
                clashes.append(f"{frag}: [{k}.{i}] is at {ak[1]} bit {ak[2]}, already [{addr_owner[ak]}]; kept the first")
                continue
            if ak:
                addr_owner[ak] = f"{k}.{i}"
            if (k, i) in index:
                n = index[(k, i)]
                old = bl[n][3]
                # keep blank/comment lines that trailed the old entry (they separate sections)
                tail = []
                for l in reversed(old):
                    if l.strip() == "" or l.lstrip().startswith("#"):
                        tail.insert(0, l)
                    else:
                        break
                bl[n] = (hdr, k, i, lines + (tail if tail else [""]))
                replaced += 1
            else:
                added.append((k, i, lines))
    # insert new entries after the last entry of their kind
    for k, i, lines in added:
        last = max((n for n, b in enumerate(bl) if b[1] == k and b[2]), default=None)
        if last is None:
            last = next(n for n, b in enumerate(bl) if b[0] == "[signals]") - 1
        prev = bl[last]
        pl = strip_trailing(prev[3])
        trail = prev[3][len(pl):] or [""]
        bl[last] = (prev[0], prev[1], prev[2], pl + [""])
        bl.insert(last + 1, (f"[{k}.{i}]", k, i, lines + trail))
        index = {(b[1], b[2]): n for n, b in enumerate(bl) if b[2]}
    drops = set()
    for frag in sys.argv[3:]:
        for line in open(frag, encoding="utf-8").read().splitlines():
            if line.startswith("#! drop "):
                k, _, i = line[8:].strip().partition(".")
                drops.add((k, i))
    kept = [b for b in bl if (b[1], b[2]) not in drops]
    if len(kept) != len(bl):
        print(f"dropped {len(bl) - len(kept)}")
    bl = kept
    out = "\n".join(l for b in bl for l in b[3])
    if not out.endswith("\n"):
        out += "\n"
    open(sys.argv[2], "w", encoding="utf-8").write(out)
    print(f"replaced {replaced}, added {len(added)}, clashes {len(clashes)}")
    for c in clashes:
        print("CLASH", c)
    sys.exit(1 if clashes else 0)


if __name__ == "__main__":
    main()
