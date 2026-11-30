#!/bin/sh
# Checks ledger fragments (entries written apart from the ledger) against an image: the ledger
# with the fragments appended is loaded in a scratch copy of its folder, and eec-bench reports
# whether it loads, what reverify says of every reference (no logs replayed) and, with a script,
# what that script answers (for example a routine then {"cmd":"undefined"}).
#
# usage: tools/check_fragment.sh LEDGER_FOLDER IMAGE_NAME [-s SCRIPT.jsonl] FRAGMENT.toml...
#   LEDGER_FOLDER  research/09-calibrations/GTAS4 (holds ledger.toml, code.sig, roms/, evidence/)
#   IMAGE_NAME     1GAA.bin (under LEDGER_FOLDER/roms)
# Output: the scratch ledger's path, stderr of the load (a ledger that does not load says why),
# the reverify summary and failures, then the script's responses.
set -e
here=$(cd "$(dirname "$0")/.." && pwd)
root=$(cd "$here/../../.." && pwd)
bench="$root/emulator/target/release/eec-bench"
src=$(cd "$1" && pwd)
img="$2"
shift 2
script=""
if [ "$1" = "-s" ]; then script="$2"; shift 2; fi
name=$(basename "$src")
tmp="$root/emulator/target/fragcheck/$$/$name"
mkdir -p "$tmp"
ln -s "$src/roms" "$tmp/roms"
[ -e "$src/code.sig" ] && ln -s "$src/code.sig" "$tmp/code.sig"
[ -e "$src/evidence" ] && ln -s "$src/evidence" "$tmp/evidence"
cat "$src/ledger.toml" > "$tmp/ledger.toml"
for f in "$@"; do printf '\n' >> "$tmp/ledger.toml"; cat "$f" >> "$tmp/ledger.toml"; done
echo "ledger: $tmp/ledger.toml"
{
  echo '{"cmd":"reverify","logs":false}'
  [ -n "$script" ] && grep -v '^#' "$script"
} > "$tmp/../cmds.jsonl"
"$bench" --ledgers "$tmp/.." "$tmp/roms/$img" --script "$tmp/../cmds.jsonl" > "$tmp/../out.jsonl" 2> "$tmp/../err.txt" || true
cat "$tmp/../err.txt"
python3 - "$tmp/../out.jsonl" <<'EOF'
import json, sys
for i, l in enumerate(open(sys.argv[1])):
    if not l.startswith('{'):
        print(l.rstrip()); continue
    x = json.loads(l)
    c = x.get('cmd')
    if not x.get('ok'):
        print('ERROR', c, x.get('error')); continue
    if c == 'load':
        print('load: ledger %s (%s), definition %s' % (x.get('ledger'), x.get('ledger_state'), x.get('definition')))
    elif c == 'reverify':
        print('reverify: %d checks, passed %s' % (x['checks'], x['passed']))
        for f in x['failed']:
            print('  FAILED', f)
    else:
        print(json.dumps(x)[:4000])
EOF
