#!/usr/bin/env bash
# Screenshots of the real app on Linux with no desktop: Xvfb for the display, Mesa's software
# Vulkan (lavapipe) for GPUI's renderer, EEC_UI_OPEN to open windows at start, xdotool to click,
# hover and type, ImageMagick's `import` to capture. The macOS harness (`src/shots.rs`, run by
# `docs/plans/evidence/ui-shots/shoot.sh`) stays the one that writes the evidence shots; this one
# is for seeing a change on any Linux machine.
#
#   ui/shoot-linux.sh ROM OUT_DIR STEPS
#
# Needs: xvfb, mesa-vulkan-drivers, xdotool, imagemagick (apt), and a release build of eec-ui
# (EEC_UI_BIN, default target/release/eec-ui). EEC_UI_OPEN (default instruments) chooses the
# windows to open (instruments, hex, authoring, program, comma-separated; coverage turns on the
# disassembly's coverage strip); empty opens none. THEME
# (modern or retro) sets the theme for the run. LIBRARY (default the repository's research/09-calibrations)
# is the folder of ledgers, given for this run only.
#
# Nothing of the user's or the repository's is written: the routines, the settings and the
# ledger index go to OUT_DIR, and the app opens a copy of ROM in OUT_DIR/rom/ (opening a ROM with
# no ledger beside it writes one there).
#
# STEPS, one per line (# comments allowed), windows named by their title or the start of it
# (one word: the main window's title is the ROM's file name):
#   wait SECONDS
#   shot WINDOW FILE.png          capture one window
#   screen FILE.png               capture the whole screen
#   names                         print every window's id and title
#   click WINDOW X Y              left click at window coordinates
#   hover WINDOW X Y              move the pointer there and wait for a tooltip
#   type WINDOW TEXT              type into the focused field of the window
#   key WINDOW KEYS               xdotool key names, e.g. Return or ctrl+a
set -euo pipefail
rom=$(realpath "$1"); out=$(realpath -m "$2"); steps=$(realpath "$3")
here=$(cd "$(dirname "$0")" && pwd)
bin=${EEC_UI_BIN:-$here/../target/release/eec-ui}
library=${LIBRARY:-$here/../../research/09-calibrations}
mkdir -p "$out/rom"
cp "$rom" "$out/rom/"
export DISPLAY=${SHOTS_DISPLAY:-:97}
Xvfb "$DISPLAY" -screen 0 1920x1200x24 >/dev/null 2>&1 &
xvfb=$!
app=
trap 'kill $app $xvfb 2>/dev/null || true' EXIT
sleep 1
export VK_ICD_FILENAMES=${VK_ICD_FILENAMES:-/usr/share/vulkan/icd.d/lvp_icd.json}
export EEC_ROUTINES_DIR=$out/routines EEC_UI_SETTINGS=$out/settings EEC_LEDGER_INDEX=$out/ledger-index
export EEC_LEDGERS_DIR=$library
export EEC_UI_OPEN=${EEC_UI_OPEN-instruments}
if [ -n "${THEME:-}" ]; then printf 'theme = %s\n' "$THEME" >"$EEC_UI_SETTINGS"; fi
"$bin" "$out/rom/$(basename "$rom")" --run >"$out/app.log" 2>&1 &
app=$!
sleep 8
win() { xdotool search --name "^$1\$" | head -1 | grep . || xdotool search --name "^$1" | head -1; }
# With no window manager every window opens at the same place: spread them so each is clickable.
x=0
for name in Instruments Hex Authoring Program; do
    id=$(win "$name" || true)
    if [ -n "$id" ]; then x=$((x + 1)); xdotool windowmove "$id" $((x * 60)) $((x * 40)); fi
done
while read -r cmd a b c rest; do
    case "$cmd" in
        ''|'#'*) ;;
        wait) sleep "$a" ;;
        shot) xdotool windowraise "$(win "$a")"; sleep 0.5; import -window "$(win "$a")" "$out/$b" ;;
        screen) import -window root "$out/$a" ;;
        names) for id in $(xdotool search --name '.'); do echo "$id $(xdotool getwindowname "$id")"; done ;;
        click) id=$(win "$a"); xdotool windowraise "$id"; sleep 0.3; xdotool mousemove --window "$id" "$b" "$c" click 1; sleep 1 ;;
        hover) id=$(win "$a"); xdotool windowraise "$id"; sleep 0.3; xdotool mousemove --window "$id" "$b" "$c"; sleep 1.5 ;;
        type) id=$(win "$a"); xdotool windowraise "$id"; xdotool type --delay 20 "$b${c:+ $c}${rest:+ $rest}"; sleep 0.5 ;;
        key) id=$(win "$a"); xdotool windowraise "$id"; xdotool key "$b"; sleep 0.5 ;;
        *) echo "unknown step: $cmd" >&2; exit 2 ;;
    esac
done <"$steps"
echo "shots in $out"
