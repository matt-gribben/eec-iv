#!/usr/bin/env python3
"""Move every member image beside the ledger (or group file) that lists it.

A member image of research/09-calibrations/<folder>/ledger.toml or <folder>/group.toml moves to
research/09-calibrations/<folder>/roms/<file name>. Inside one folder, a file name that collides
case-insensitively with another member's keeps its name only for the ledger's reference member (for
a group file, which has no reference: the first in catalog.tsv order); every other colliding member
becomes <member id><original extension>. Images in no ledger (roms/public/unknown-layout/,
roms/test-programs/) do not move.

Run from the repo root:
  python3 research/09-calibrations/tools/rom-move/move.py . [--write | --apply | --check]

  (no flag)  print the mapping, old -> new, in catalog.tsv order
  --write    also write research/09-calibrations/roms/MOVED.tsv (old_path relative to roms/,
             new_path relative to research/09-calibrations/, sha256)
  --apply    run `git mv` for every row of MOVED.tsv whose old path still exists
  --check    exit 1 unless every MOVED.tsv row's new path exists (exact case) with its sha256 and
             its old path is gone

The mapping is computed from the ledgers as they were before the move (member image paths relative
to roms/). After the move the ledgers name roms/<file>, so --write is a one-shot; --check and
MOVED.tsv are what stay.
"""
import collections, glob, hashlib, os, subprocess, sys, tomllib

sys.dont_write_bytecode = True
REPO = sys.argv[1]
FLAGS = set(sys.argv[2:])
CAL = os.path.join(REPO, "research/09-calibrations")
ROMS = os.path.join(CAL, "roms")
MOVED = os.path.join(ROMS, "MOVED.tsv")
HEADER = "old_path\tnew_path\tsha256\n"


def sha256(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def mapping():
    order = {}
    with open(os.path.join(ROMS, "public/catalog.tsv")) as f:
        for i, line in enumerate(f):
            if i:
                order["public/" + line.rstrip("\n").split("\t")[1]] = i
    rows = []
    files = sorted(glob.glob(os.path.join(CAL, "*/ledger.toml"))) + sorted(glob.glob(os.path.join(CAL, "*/group.toml")))
    for path in files:
        with open(path, "rb") as f:
            d = tomllib.load(f)
        folder = os.path.basename(os.path.dirname(path))
        ref = d.get("identity", {}).get("reference")
        for mid, m in d.get("members", {}).items():
            if m["image"] not in order:
                sys.exit(f"{path}: member {mid} image {m['image']} is not a catalog.tsv row")
            rows.append((folder, mid, m["image"], mid == ref, m["sha256"]))
    seen = collections.Counter(r[2] for r in rows)
    twice = [i for i, n in seen.items() if n > 1]
    if twice:
        sys.exit(f"an image is a member twice: {twice}")
    by_folder = collections.defaultdict(list)
    for r in rows:
        by_folder[r[0]].append(r)
    out = []
    for folder, rs in by_folder.items():
        names = collections.Counter(os.path.basename(r[2]).lower() for r in rs)
        for r in rs:
            name = os.path.basename(r[2])
            if names[name.lower()] > 1:
                same = [x for x in rs if os.path.basename(x[2]).lower() == name.lower()]
                keeper = [x for x in same if x[3]] or sorted(same, key=lambda x: order[x[2]])[:1]
                if r is not keeper[0]:
                    name = r[1] + os.path.splitext(name)[1]
            out.append((r[2], f"{folder}/roms/{name}", r[4]))
    dest = collections.Counter(o[1].lower() for o in out)
    clash = [k for k, n in dest.items() if n > 1]
    if clash:
        sys.exit(f"two images map to one path: {clash}")
    out.sort(key=lambda o: order[o[0]])
    return out


def read_moved():
    with open(MOVED) as f:
        lines = f.read().splitlines()
    if lines[0] + "\n" != HEADER:
        sys.exit(f"{MOVED}: unexpected header")
    return [tuple(l.split("\t")) for l in lines[1:] if l]


def exists_exact(path):
    """True when `path` exists with exactly this spelling (APFS is case-insensitive)."""
    d, name = os.path.split(path)
    return os.path.isdir(d) and name in os.listdir(d)


def main():
    if "--apply" in FLAGS:
        for old, new, _ in read_moved():
            src = os.path.join(ROMS, old)
            if not os.path.exists(src):
                continue
            dst = os.path.join(CAL, new)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            subprocess.run(["git", "mv", src, dst], check=True)
        return
    if "--check" in FLAGS:
        bad = []
        rows = read_moved()
        for old, new, sha in rows:
            p = os.path.join(CAL, new)
            if not exists_exact(p):
                bad.append(f"missing {new}")
            elif sha256(p) != sha:
                bad.append(f"sha256 differs {new}")
            if os.path.exists(os.path.join(ROMS, old)):
                bad.append(f"still present {old}")
        for b in bad:
            print(b)
        print(f"{len(rows)} rows, {len(bad)} problems")
        sys.exit(1 if bad else 0)
    out = mapping()
    for old, new, sha in out:
        if sha256(os.path.join(ROMS, old)) != sha:
            sys.exit(f"{old}: sha256 differs from its ledger member")
        print(f"{old} -> {new}")
    print(f"{len(out)} moves")
    if "--write" in FLAGS:
        with open(MOVED, "w") as f:
            f.write(HEADER)
            for row in out:
                f.write("\t".join(row) + "\n")


main()
