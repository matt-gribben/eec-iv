# Helpers for driving eec-ui for screenshots (macOS, zsh or bash). Source this file.
#
# Needs: SCRATCH (a scratch folder; the build, the compiled driver and the saved-routines folder go
# there), ROM (the image to open), and OUT (where shots go). BIN defaults to the release build in
# $SCRATCH/target. Every click, scroll and keystroke is refused unless eec-ui is running, its window
# is found, the point is inside that window, and (for keys) eec-ui is the frontmost process.

: "${SCRATCH:?set SCRATCH to a scratch folder}"
HERE=${HERE:-$(cd "$(dirname "${BASH_SOURCE[0]:-${(%):-%x}}")" && pwd)}
D=$SCRATCH/drive
BIN=${BIN:-$SCRATCH/target/release/eec-ui}
: "${OUT:?set OUT to the shot folder}"
mkdir -p "$OUT" "$SCRATCH/routines"
[ -x "$D" ] || swiftc -O "$HERE/drive.swift" -o "$D"

# The eec-ui window whose title contains $1 (default "Emulator" before S1e, the ROM name after):
# "id x y w h title".
win() { "$D" windows eec-ui | grep -- "${1:-$MAIN_TITLE}" | head -1; }
wid() { win "$1" | awk '{print $1}'; }
frontmost() { osascript -e 'tell application "System Events" to get name of first process whose frontmost is true'; }
front() { osascript -e 'tell application "System Events" to set frontmost of (first process whose name is "eec-ui") to true' >/dev/null; }

# Window-relative point to screen point, or nothing (and a message) when it is not inside the window.
at() {
    local w x y ww wh
    w=$(win "$3")
    if [ -z "$w" ]; then echo "no eec-ui window '$3'" >&2; return 1; fi
    read -r _ x y ww wh _ <<< "$w"
    if [ "$1" -lt 0 ] || [ "$2" -lt 0 ] || [ "$1" -ge "$ww" ] || [ "$2" -ge "$wh" ]; then echo "($1,$2) is outside the window" >&2; return 1; fi
    echo "$((x + $1)) $((y + $2))"
}
# c X Y [WINDOW]: left click at window-relative X Y.
c() { local p px py; p=$(at "$1" "$2" "$3") || return 1; read -r px py <<< "$p"; "$D" click "$px" "$py"; sleep 0.4; }
# sc X Y LINES [WINDOW]: scroll wheel at window-relative X Y (negative LINES scrolls down).
sc() { local p px py; p=$(at "$1" "$2" "$4") || return 1; read -r px py <<< "$p"; "$D" scroll "$px" "$py" "$3"; sleep 0.4; }
# hover X Y [WINDOW]: move the mouse there (for tooltip shots).
hover() { local p px py; p=$(at "$1" "$2" "$3") || return 1; read -r px py <<< "$p"; "$D" move "$px" "$py"; }
keys_ok() { [ "$(frontmost)" = "eec-ui" ] || { echo "eec-ui is not frontmost; key refused" >&2; return 1; }; }
# key K [MODIFIERS]: e.g. key k "command down".
key() { keys_ok || return 1; osascript -e "tell application \"System Events\" to keystroke \"$1\"${2:+ using {$2}}" >/dev/null; sleep 0.4; }
space() { keys_ok || return 1; osascript -e 'tell application "System Events" to key code 49' >/dev/null; sleep 0.4; }

# keep NAME: whether shot NAME is wanted; SHOTS (e.g. "01 02 12") keeps only those numbers, so a
# run can retake part of the set (the views are still driven in order, only the files differ).
keep() { [ -z "${SHOTS:-}" ] || [[ " $SHOTS " == *" ${1%%-*} "* ]]; }
# snap NAME [WINDOW]: capture the window as it is (mouse left where it is).
snap() { keep "$1" || return 0; screencapture -o -x -l"$(wid "$2")" "$OUT/$1.png" && echo "$OUT/$1.png"; }
# shot NAME [WINDOW]: move the mouse off the window first (no hover state or tooltip), then capture.
shot() { "$D" move 2 2; sleep 0.4; snap "$@"; }

# launch [ARGS...]: start eec-ui (closing any running one), bring it to the front and focus it.
launch() {
    pkill -x eec-ui; sleep 1
    (EEC_ROUTINES_DIR="$SCRATCH/routines" nohup "$BIN" "$@" >"$SCRATCH/ui.log" 2>&1 &)
    local n=0
    until "$D" windows eec-ui | grep -q .; do sleep 0.3; n=$((n + 1)); [ $n -gt 100 ] && { echo "no window" >&2; return 1; }; done
    sleep 1.5; front; sleep 0.5
    c 640 15 # the title bar: makes the window key, so the first real click is not swallowed
}
