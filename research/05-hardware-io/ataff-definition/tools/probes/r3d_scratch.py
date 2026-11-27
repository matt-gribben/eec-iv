#!/usr/bin/env python3
"""Build the scratch ledger folder and engine file of r3-fuel-scaling.md section 6 (an experiment:
the traced values, nothing fitted; the repository's files are not touched).

usage: python3 -I r3d_scratch.py REPO OUT_DIR
then:  PROBE_CORPUS=OUT_DIR/corpus cargo test --release --test probe_r3d -- --nocapture

OUT_DIR/corpus/ATAFF/ledger.toml: the MAF curve's y_scale 0.142574 kg/h (2^-31 lb per 5.333 us
tick), the role injectors.dead_time on 1:32B0, and [machine] power_on_ram for the adaptive fuel
tables. OUT_DIR/definitions/: a copy of emulator/definitions with the Duratec file's injector
slopes and breakpoint from 1:32AC, 1:32AA and 1:25DA. The engine file is found up the folders from
the ledger, so OUT_DIR must not sit under a folder that has its own `definitions`.
"""
import os
import re
import shutil
import sys

repo, out = sys.argv[1:3]
LB = 453.59237
os.makedirs(f"{out}/corpus/ATAFF", exist_ok=True)
for f in ("ledger.toml", "code.sig"):
    shutil.copy(f"{repo}/research/09-calibrations/ATAFF/{f}", f"{out}/corpus/ATAFF/{f}")
shutil.copytree(f"{repo}/emulator/definitions", f"{out}/definitions", dirs_exist_ok=True)
p = f"{out}/corpus/ATAFF/ledger.toml"
s = open(p).read()
i = s.index("[function.maf]")
j = s.index("y_scale    = 0.1\n", i)
s = s[:j] + "y_scale    = 0.142574\n" + s[j + len("y_scale    = 0.1\n"):]
i = s.index("[function.fn_32b0]")
j = s.index("y_decimals = 3\n", i) + len("y_decimals = 3\n")
s = s[:j] + 'role       = "injectors.dead_time"\naxes       = "as_role"\n' + s[j:]
assert "[machine]\n" in s
s = s.replace("[machine]\n", '[machine]\npower_on_ram = { v = ["0x0B00..0x0BAB 0xFF"], label = "INFERENCE", src = "scratch" }\n')
open(p, "w").write(s)
p = f"{out}/definitions/engines/ford-duratec-2.5-24v-v6.toml"
s = open(p).read()
for k, v in (("injector_low_flow", 12313 / 2**21 * LB), ("injector_flow", 11792 / 2**21 * LB), ("injector_breakpoint", 236 / 2**25 * LB)):
    s, n = re.subn(r"(?m)^(" + k + r"\s*=\s*\{ v = )[0-9.]+", lambda m: m.group(1) + ("%.7g" % v), s)
    assert n == 1
    print(k, "%.7g" % v)
open(p, "w").write(s)
