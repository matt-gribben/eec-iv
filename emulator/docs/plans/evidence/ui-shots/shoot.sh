#!/bin/zsh
# Takes the screenshot sets with the headless harness (ui/src/shots.rs): GPUI's test platform with
# its offscreen Metal renderer, so no window opens on the desktop and no input is posted.
#   SCRATCH=... [ROM=...] [OTHER_ROM=...] [DCL_ROM=...] [EDIS_ROM=...] [DIFFERS_ROM=...] [DEF_ROMS=a:b:c] [VET1_ROM=...] [T4J1_ROM=...] [ANTI_ROM=...] [LIBRARY=...] [SHOTS="01 12"] [THEMES="modern retro"] zsh shoot.sh
# Modern goes to ../ui-after/, Retro to ../ui-retro/shots/, each shot with bounds/NAME.txt, and
# ../ui-retro/shots/bounds-compare.txt compares the two themes' panel bounds (the run fails if
# they differ). See README.md.
set -eu
: "${SCRATCH:?set SCRATCH to a scratch folder}"
HERE=$(cd "$(dirname "$0")" && pwd)
EMU=$(cd "$HERE/../../../.." && pwd)
ROOT=$(cd "$EMU/.." && pwd)
ROM=${ROM:-$ROOT/research/09-calibrations/GUFB/roms/A9L.BIN}
OTHER_ROM=${OTHER_ROM:-$ROOT/research/09-calibrations/d444a58c/roms/A9P.BIN}
DCL_ROM=${DCL_ROM:-$ROOT/research/09-calibrations/b35a6967/roms/X1L.bin}
EDIS_ROM=${EDIS_ROM:-$ROOT/research/09-calibrations/58665f2f/roms/ANY1.bin}
DIFFERS_ROM=${DIFFERS_ROM:-$ROOT/research/09-calibrations/58665f2f/roms/KIP0.bin}
CAL=$ROOT/research/09-calibrations
DEF_ROMS=${DEF_ROMS:-$CAL/CZAW0-e708e5b1/roms/T4J1.BIN:$CAL/50a1cbf8/roms/VET1.BIN:$CAL/GHAJ0/roms/ANTI.bin}
VET1_ROM=${VET1_ROM:-$CAL/50a1cbf8/roms/VET1.BIN}
T4J1_ROM=${T4J1_ROM:-$CAL/CZAW0-e708e5b1/roms/T4J1.BIN}
ANTI_ROM=${ANTI_ROM:-$CAL/GHAJ0/roms/ANTI.bin}
mkdir -p "$SCRATCH/shots-routines"
# The copies of the ROM the identity shots open, and the index of ledgers written beside them,
# start empty every run (a ledger left beside a copy would read "Beside ROM" where "Written" was).
if [ -d "$SCRATCH/shots-beside" ]; then chmod -R u+w "$SCRATCH/shots-beside"; rm -rf "$SCRATCH/shots-beside"; fi
rm -f "$SCRATCH/shots-ledger-index"
cd "$EMU"
# The scratch target directory, never the shared emulator/target; the routines folder and the
# settings file and the ledger index point into the scratch folder, so the user's own are never
# read or written. Each launch's settings name one library folder, the repository's (nothing is
# compiled into the app); EEC_LEDGERS_DIR is left empty so it adds none.
CARGO_TARGET_DIR="$SCRATCH/target" \
EEC_ROUTINES_DIR="$SCRATCH/shots-routines" \
EEC_UI_SETTINGS="$SCRATCH/shots-ui-settings" \
EEC_LEDGER_INDEX="$SCRATCH/shots-ledger-index" \
EEC_LEDGERS_DIR= \
EEC_SHOTS_LIBRARY="${LIBRARY:-$ROOT/research/09-calibrations}" \
EEC_SHOTS_DCL_ROM="$DCL_ROM" \
EEC_SHOTS_EDIS_ROM="$EDIS_ROM" \
EEC_SHOTS_DIFFERS_ROM="$DIFFERS_ROM" \
EEC_SHOTS_DEF_ROMS="$DEF_ROMS" \
EEC_SHOTS_VET1_ROM="$VET1_ROM" \
EEC_SHOTS_T4J1_ROM="$T4J1_ROM" \
EEC_SHOTS_ANTI_ROM="$ANTI_ROM" \
EEC_SHOTS_ROM="$ROM" \
EEC_SHOTS_OTHER_ROM="$OTHER_ROM" \
EEC_SHOTS="${SHOTS:-}" \
EEC_SHOTS_THEMES="${THEMES:-modern retro}" \
    cargo test --release -p eec-ui --features shots shots -- --ignored --nocapture
