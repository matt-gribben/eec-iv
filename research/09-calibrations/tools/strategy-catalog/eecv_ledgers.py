#!/usr/bin/env python3
"""EEC-V build plan V3c (D11): every research/09-calibrations/<G>/group.toml becomes ledgers.

Usage (from the repo root): python3 research/09-calibrations/tools/strategy-catalog/eecv_ledgers.py . IDS SIGS

after `cargo run --release --example eecv_identities -- --sigs SIGS > IDS` in emulator/. It is
how the 15 group files became ledgers on 2026-11-25, and how a group file import.py writes for a
new EEC-V row becomes its ledger.

ids.tsv (from `cargo run --release --example eecv_identities -- --sigs DIR`): image, key,
calibration, fingerprint, instructions. A group whose members give one key becomes
<G>/ledger.toml. A group whose members give several keys keeps the key of most members in <G>
(ties: the key of the group's first member), and each other key gets <G>-<key8>/ledger.toml with
its member images moved beside it (git mv) and a row in <G>/MOVED.tsv. Each ledger gets code.sig
(the signature of its key, named by its strategy) and `[identity] aliases = ["eecv-<G>"]`; the
split ledgers have no [catalogue] (gen.py joins them to <G>'s row by that alias).
"""
import os, re, subprocess, sys, tomllib
from collections import OrderedDict

repo, ids_path, sigs = sys.argv[1:4]
CAL = os.path.join(repo, "research/09-calibrations")

ids = {}
for line in open(ids_path).read().splitlines()[1:]:
    f = line.split("\t")
    ids[f[0]] = {"key": f[1], "cal": f[2], "fp": f[3]}

def sig_named(key, name):
    """The signature of `key` with its name set to `name` (the ledger's strategy)."""
    b = open(os.path.join(sigs, f"{key}.code.sig"), "rb").read()
    assert b[:8] in (b"EECSIG\x00\x01", b"EECSIG\x00\x02"), key
    n = b[20]
    return b[:20] + bytes([len(name)]) + name.encode() + b[21 + n:]

def split_sections(text):
    """(preamble, [(header, body)]) with each body ending before the next header line."""
    parts = re.split(r"(?m)^(\[[^\]\n]+\]\n)", text)
    pre, out = parts[0], []
    for i in range(1, len(parts), 2):
        out.append((parts[i], parts[i + 1]))
    return pre, out

def member_lines(body, m):
    """A member's body with its identity fields after sha256 (aligned as the group file aligns)."""
    lines = body.splitlines(keepends=True)
    out = []
    for l in lines:
        out.append(l)
        if l.startswith("sha256"):
            out.append(f'calibration        = "{m["cal"]}"\n')
            out.append(f'fingerprint        = "{m["fp"]}"\n')
            out.append("definition_checked = false\n")
    return "".join(out)

moved_all = []
for g in sorted(os.listdir(CAL)):
    gpath = os.path.join(CAL, g, "group.toml")
    if not os.path.isfile(gpath):
        continue
    text = open(gpath).read()
    led = tomllib.loads(text)
    group_id = led["identity"]["group"]
    members = list(led["members"].items())
    by_key = OrderedDict()
    for mid, m in members:
        rel = f"{g}/{m['image']}"
        by_key.setdefault(ids[rel]["key"], []).append(mid)
    first_key = ids[f"{g}/{members[0][1]['image']}"]["key"]
    main = max(by_key, key=lambda k: (len(by_key[k]), k == first_key))
    pre, secs = split_sections(text)
    has_profile = any(h == "[profile]\n" for h, _ in secs)

    def ledger_text(key, keep, strategy, catalogue_main):
        ref = keep[0]
        head = (
            'schema = "ledger/1"\n\n'
            f"# Strategy ledger for {strategy} (8065 code), converted from the EEC-V group file {g}/group.toml\n"
            "# (emulator/docs/plans/evidence/eec-v/build-plan.md V3c, D11): a stub ledger (ledger-format.md\n"
            "# section 14.7) with the key of the 8065 walk by banks (EEC-V V3b). Edit this file, then\n"
            "# regenerate the catalogue with tools/strategy-catalog/gen.py.\n\n"
        )
        out = [head]
        for h, body in secs:
            if h == "[identity]\n":
                b = body
                b = re.sub(r'(?m)^group\s*=\s*"[^"]*"\n', f'key        = "{key}"\n', b)
                b = re.sub(r'(?m)^strategy\s*=\s*"[^"]*"\n', f'strategy   = "{strategy}"\nreference  = "{ref}"\naliases    = ["{group_id}"]\nsignature  = "code.sig"\n', b)
                if strategy != g:
                    b = re.sub(r'(?m)^short_name\s*=\s*"[^"]*"\n', f'short_name = "{strategy}"\n', b)
                b = re.sub(r'(?m)^src\s*=\s*"([^"]*)"\n', lambda mm: f'src        = "{mm.group(1)}; key: the 8065 walk by banks (EEC-V V3b), emulator/examples/eecv_identities.rs"\n', b)
                out.append(h + b)
            elif h.startswith("[members."):
                mid = h[len("[members."):-2]
                if mid not in keep:
                    continue
                m = led["members"][mid]
                out.append(h + member_lines(body, ids[f"{g}/{m['image']}"]))
            elif h == "[catalogue]\n" and not catalogue_main:
                # The catalogue keeps one row per group: gen.py joins this ledger to <G>'s row
                # by its alias.
                continue
            else:
                out.append(h + body)
        t = "".join(out)
        if not has_profile:
            t = t.rstrip("\n") + "\n\n[profile]\ncapabilities = []\n"
        return t

    # The main ledger stays in the group's folder.
    main_text = ledger_text(main, by_key[main], g, True)
    open(os.path.join(CAL, g, "ledger.toml"), "w").write(main_text)
    open(os.path.join(CAL, g, "code.sig"), "wb").write(sig_named(main, g))
    subprocess.run(["git", "-C", repo, "rm", "-q", os.path.relpath(gpath, repo)], check=True)
    for key, keep in by_key.items():
        if key == main:
            continue
        name = f"{g}-{key[3:11]}"
        d = os.path.join(CAL, name)
        os.makedirs(os.path.join(d, "roms"), exist_ok=True)
        for mid in keep:
            img = led["members"][mid]["image"]
            src, dst = os.path.join(CAL, g, img), os.path.join(d, img)
            subprocess.run(["git", "-C", repo, "mv", os.path.relpath(src, repo), os.path.relpath(dst, repo)], check=True)
            moved_all.append((g, f"{g}/{img}", f"{name}/{img}"))
        open(os.path.join(d, "ledger.toml"), "w").write(ledger_text(key, keep, name, False))
        open(os.path.join(d, "code.sig"), "wb").write(sig_named(key, name))
    print(g, "->", len(by_key), "ledgers", {k: len(v) for k, v in by_key.items()})

groups = sorted({g for g, _, _ in moved_all})
for g in groups:
    rows = [(o, n) for gg, o, n in moved_all if gg == g]
    with open(os.path.join(CAL, g, "MOVED.tsv"), "w") as f:
        f.write("old_path\tnew_path\n")
        for o, n in rows:
            f.write(f"{o}\t{n}\n")
print("moved", len(moved_all))
