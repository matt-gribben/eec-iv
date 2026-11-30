#!/bin/sh
# Runs eec-bench scripts on an image and keeps each log beside its script.
# usage: tools/run.sh IMAGE runs/NAME.jsonl...   (writes runs/NAME.log for each)
# Lines starting with '#' are comments (the first says what the run is for). eec-bench is
# emulator/target/release/eec-bench (cargo build --release -p eec-bench).
here=$(cd "$(dirname "$0")/.." && pwd)
bench="$here/../../../emulator/target/release/eec-bench"
img="$1"
shift
for script in "$@"; do
  log="${script%.jsonl}.log"
  grep -v '^#' "$script" | "$bench" "$img" > "$log" 2>&1
  echo "$log: $(wc -l < "$log") lines"
done
