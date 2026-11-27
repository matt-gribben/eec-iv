#!/bin/bash
# Runs the cold-start-plant probes (tools/cold_start_plant_probe.rs, research note
# ../cold-start-plant.md) in an emulator tree and writes their logs.
#
#   cold_start_plant.sh <emulator dir> <log prefix> [set ...]
#
# <emulator dir> is the `emulator/` folder of any checkout of this repository (HEAD, or a scratch
# worktree of an older commit: `git worktree add --detach <dir> bb48a9f`). The probe is copied to
# its tests/ as zz_vet1_cs.rs and removed again. In a tree whose plant has no port film (before
# 4effc30) or no `fuel_film_ref_rpm` (before ae9b449) the film switches are stubbed out and the
# combustion torque reads NaN. Sets (default: all): window, rev, cold, ab.
E=$(cd "$1" && pwd) || exit 1
P=$2
shift 2
SETS=${*:-window rev cold ab}
HERE=$(cd "$(dirname "$0")" && pwd)
T=$E/tests/zz_vet1_cs.rs
if grep -q "pub fuel_film" "$E/src/engine.rs" && grep -q "ref_rpm" "$E/src/defs.rs"; then
  cp "$HERE/cold_start_plant_probe.rs" "$T"
else
  sed -e 's/e.combustion_nm()/f64::NAN/' -e '/^\/\/\/ VET1_FILM = off/,/^}$/d' -e '/^fn film_consts/,/^}$/d' -e '/^fn film_range/,/^}$/d' "$HERE/cold_start_plant_probe.rs" > "$T"
  echo 'fn film_mode(_h: &mut BenchHost, _var: &str) {}' >> "$T"
  echo 'fn film_consts(_h: &mut BenchHost) {}' >> "$T"
  echo 'fn film_range(_h: &mut BenchHost) {}' >> "$T"
fi
run() { # run <log> <test> [VAR=value ...]
  local log=$1 test=$2
  shift 2
  echo "# $* cargo test --test zz_vet1_cs $test -- --nocapture" > "$log"
  (cd "$E" && env "$@" cargo test --test zz_vet1_cs "$test" -- --nocapture 2>&1 | grep -v "^warning\|^ *|\|^ *=\|^$\|Compiling\|Finished\|Running\|^running") >> "$log"
}
for s in $SETS; do
  case $s in
    window) run "${P}_window.log" probe_closed_loop
            run "${P}_window_instr.log" probe_cl_window ;;
    rev)    run "${P}_rev.log" probe_rev VET1_PIPS=0.3 ;;
    cold)   for t in -30 -27 -25 -20 -7 0 20; do run "${P}_cold_${t}.log" probe_cold VET1_T=$t VET1_SECS=4 VET1_EVERY=50 VET1_PULSES=1; done ;;
    ab)     run "${P}_rev_film_off.log" probe_rev VET1_FILM_AT_LIMIT=off VET1_PIPS=0.3
            run "${P}_rev_film_sec.log" probe_rev VET1_FILM=sec
            i=0
            for v in "VET1_FILM=sec" "VET1_FILM=range" "VET1_TAU=7" "VET1_TAU=6" "VET1_TAU=5" "VET1_TAU=2" "VET1_V=0.06" "VET1_V=0.07" "VET1_V=0.10" "VET1_U=0.3" "VET1_U=0.2" "VET1_HOLD=6 VET1_SECS=8"; do
              i=$((i + 1))
              run "${P}_cold_ab_$i.log" probe_cold VET1_T=-30 VET1_SECS=4 VET1_EVERY=100 $v
            done ;;
  esac
done
rm -f "$T"
