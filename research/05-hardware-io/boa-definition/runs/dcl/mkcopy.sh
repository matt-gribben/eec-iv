#!/bin/sh
# Builds the scratch ledger copies the DCL runs use (the fragments are not merged yet):
# emulator/target/fragcheck/dcl-p7/{GTAS4,7af4e252}/ with ledger.toml + the fragment appended and
# "dcl" added to [profile] capabilities; roms and evidence symlinked.
# usage (from the repo root): sh research/05-hardware-io/boa-definition/runs/dcl/mkcopy.sh
set -e
root=$(pwd)
out="$root/emulator/target/fragcheck/dcl-p7"
frag="$root/research/05-hardware-io/boa-definition/fragments"
rm -rf "$out"
for pair in "GTAS4:p7-dcl.toml" "7af4e252:p7-dcl-baby.toml"; do
  name=${pair%%:*}
  f=${pair#*:}
  src="$root/research/09-calibrations/$name"
  mkdir -p "$out/$name"
  ln -s "$src/roms" "$out/$name/roms"
  ln -s "$src/code.sig" "$out/$name/code.sig"
  ln -s "$src/evidence" "$out/$name/evidence"
  if [ -e "$frag/$f" ]; then
    sed 's/^capabilities = \["definition",/capabilities = ["dcl", "definition",/' "$src/ledger.toml" > "$out/$name/ledger.toml"
    printf '\n' >> "$out/$name/ledger.toml"; cat "$frag/$f" >> "$out/$name/ledger.toml"
  else
    cp "$src/ledger.toml" "$out/$name/ledger.toml"
  fi
done
echo "$out"
