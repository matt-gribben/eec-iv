#!/bin/sh
# Recreate the scratch ledger copies the r13 experiments load with `--ledgers DIR` (r13-sensor-faults.md
# section 1). Each is a copy of research/09-calibrations/ATAFF (ledger, code.sig, ROM) with ONE change.
# They are experiments: the repository ledger is not changed.
# usage: sh make_scratch_ledgers.sh REPO_ROOT OUT_DIR
set -e
R=$1; O=$2
copy() { d=$O/$1/ATAFF; mkdir -p $d/roms; cp $R/research/09-calibrations/ATAFF/ledger.toml $R/research/09-calibrations/ATAFF/code.sig $d/; cp $R/research/09-calibrations/ATAFF/roms/RUTH.bin $d/roms/; echo $d/ledger.toml; }
# The bench's MAF pin fed a fixed converter word (a bench supply on the signal wire): bench.koeo_ad_counts + ["maf", W].
for W in 4096 4736 4800 62720 62784; do
  f=$(copy led_maf_$W)
  python3 -I - "$f" "$W" <<'PY'
import sys
p, w = sys.argv[1], sys.argv[2]
s = open(p).read(); old = '["vpwr", 29040]]'
assert s.count(old) == 1
open(p, "w").write(s.replace(old, f'["vpwr", 29040], ["maf", {w}]]'))
PY
done
# A wire held on the engine plant: a second signal name on the pin, listed in plant.driven_ad and held.
hold() {
  f=$(copy $1)
  python3 -I - "$f" "$2" "$3" "$4" <<'PY'
import sys
p, name, pin, v = sys.argv[1:5]
s = open(p).read()
for old, new in [("[signals]\n", f'[signals]\n{name} = {{ pin = "{pin}", display = "W", label = "INFERENCE", src = "r13 experiment" }}\n'),
                 ('driven_ad      = { v = ["tp", "ect",', f'driven_ad      = {{ v = ["{name}", "tp", "ect",'),
                 ("[plant.inputs]\n", f'[plant.inputs]\nheld = {{ v = [["{name}", {v}]], label = "INFERENCE", src = "r13 experiment" }}\n')]:
    assert s.count(old) == 1
    s = s.replace(old, new)
open(p, "w").write(s)
PY
}
hold led_ect_open ect_wire ad:8 1000
hold led_maf_open maf_wire ext:1 0
