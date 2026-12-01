#!/bin/sh
# Runs eec-bench scripts on 1GAA or BABY with the scratch ledger copies (mkcopy.sh), so the DCL
# profile of the fragments is loaded; each log lands beside its script.
# usage (from the repo root): sh research/05-hardware-io/boa-definition/runs/dcl/run.sh 1GAA|BABY runs/dcl/NAME.jsonl...
root=$(pwd)
bench="$root/emulator/target/release/eec-bench"
led="$root/emulator/target/fragcheck/dcl-p7"
case "$1" in
  1GAA) img="$led/GTAS4/roms/1GAA.bin" ;;
  BABY) img="$led/7af4e252/roms/BABY.bin" ;;
  *) echo "1GAA or BABY"; exit 2 ;;
esac
shift
for script in "$@"; do
  log="${script%.jsonl}.log"
  grep -v '^#' "$script" | "$bench" --ledgers "$led" "$img" > "$log" 2>&1
  echo "$log: $(wc -l < "$log") lines"
done
