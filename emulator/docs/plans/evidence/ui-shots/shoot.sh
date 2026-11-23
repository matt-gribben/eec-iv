#!/bin/zsh
# Takes the screenshot sets with the headless harness (ui/src/shots.rs): GPUI's test platform with
# its offscreen Metal renderer, so no window opens on the desktop and no input is posted.
#   SCRATCH=... [ROM=...] [OTHER_ROM=...] [SHOTS="01 12"] [THEMES="modern retro"] zsh shoot.sh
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
mkdir -p "$SCRATCH/shots-routines"
cd "$EMU"
# The scratch target directory, never the shared emulator/target; the routines folder and the
# settings file point into the scratch folder, so the user's own are never read or written. The
# repository's ledgers are the app's library for the run (nothing is compiled into the app).
CARGO_TARGET_DIR="$SCRATCH/target" \
EEC_ROUTINES_DIR="$SCRATCH/shots-routines" \
EEC_UI_SETTINGS="$SCRATCH/shots-ui-settings" \
EEC_LEDGERS_DIR="${LEDGERS:-$ROOT/research/09-calibrations}" \
EEC_SHOTS_ROM="$ROM" \
EEC_SHOTS_OTHER_ROM="$OTHER_ROM" \
EEC_SHOTS="${SHOTS:-}" \
EEC_SHOTS_THEMES="${THEMES:-modern retro}" \
    cargo test --release -p eec-ui --features shots shots -- --ignored --nocapture
