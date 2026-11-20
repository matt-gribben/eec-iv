#!/bin/zsh
# Takes the 24-view set (named as evidence/ui-before/) of the build at $BIN.
#   SCRATCH=... ROM=... OUT=... TARGETS=targets-XXXX.sh zsh shoot.sh
# TARGETS names the click targets of the layout being shot (window-relative points); see README.
HERE=$(cd "$(dirname "$0")" && pwd)
source "$HERE/lib.sh"
source "$HERE/${TARGETS:?set TARGETS}"
pt() { echo ${1%,*} ${1#*,}; } # "x,y" -> "x y"
tab() { c $(pt "$1"); sleep 1; }

# Main window, A9L at 1x.
launch "$ROM"
shot 01-main-paused-memory
[ -n "${TRACE_ON:-}" ] && c $(pt $TRACE_ON)
c $(pt $RUN)
sleep 12 # the HSO log and the trace fill, so count-bearing tab labels stop moving
shot 02-main-running-memory
tab $TAB_HSO; shot 03-tab-hso-log
tab $TAB_TRACE; [ -n "${TRACE_RECORD:-}" ] && { c $(pt $TRACE_RECORD); sleep 2; }; shot 04-tab-trace
tab $TAB_ENGINE; shot 05-tab-engine-off
sc $(pt $RIGHT_PANEL) -3; shot 06-right-panel-scrolled-1
sc $(pt $RIGHT_PANEL) -3; shot 07-right-panel-scrolled-2
sc $(pt $RIGHT_PANEL) -30; shot 08-right-panel-scrolled-3
sc $(pt $RIGHT_PANEL) 40
sc $(pt $LEFT_PANEL) -30; shot 09-left-panel-scrolled
sc $(pt $LEFT_PANEL) 40
c $(pt $USE_ENGINE); sleep 1; shot 10-tab-engine-stopped
c $(pt $START); snap 11-engine-cranking
sleep 8; shot 12-engine-running
sc $(pt $ENGINE_BODY) -10; shot 13-engine-running-scrolled
sc $(pt $ENGINE_BODY) 20
tab $TAB_ROUTINES; shot 14-tab-routines
c $(pt $ROUTINE_RUN); sleep 6; shot 15-routine-running
if [ -n "${EXTRAS:-}" ]; then
    # The engine's controls while the routine drives them (indicators, not moving sliders).
    tab ${TAB_ENGINE_TALL:-$TAB_ENGINE}; shot 25-engine-during-routine; tab $TAB_ROUTINES
fi

# Instruments, while the routine runs.
c $(pt $INSTRUMENTS); sleep 2
shot 16-instruments-dashboard $INS_TITLE
c $(pt $INS_TABLES) $INS_TITLE; sleep 1; shot 17-instruments-tables $INS_TITLE
c $(pt $INS_CURVES) $INS_TITLE; sleep 1; shot 18-instruments-curves $INS_TITLE
c $(pt $CURVE_LIVE) $INS_TITLE; sleep 1; shot 19-curves-live $INS_TITLE
c $(pt $INS_TABLES) $INS_TITLE; c $(pt $TABLE_LAMBDA) $INS_TITLE; sleep 1; shot 20-tables-live-lambda $INS_TITLE
c $(pt $AFR_TOGGLE) $INS_TITLE; sleep 1; shot 21-tables-live-afr $INS_TITLE
c $(pt $FOUND_TABLE) $INS_TITLE; sleep 1; shot 22-tables-found $INS_TITLE

# A short routine to its end ("Stall and restart", about 15 s emulated, run at 10x).
launch "$ROM"
[ -n "${TRACE_ON:-}" ] && c $(pt $TRACE_ON)
c $(pt $RUN); sleep 12
[ -n "${TRACE_RECORD:-}" ] && { tab $TAB_TRACE; c $(pt $TRACE_RECORD); }
[ -n "${ENGINE_FIRST:-}" ] && { tab $TAB_ENGINE; c $(pt $USE_ENGINE); sleep 1; }
tab $TAB_ROUTINES
c $(pt $ROUTINE_STALL); c $(pt $ROUTINE_RUN); sleep 1
c $(pt $SPEED_10X); sleep 25
shot 23-main-after-routine

# No ROM: a path that does not exist.
MAIN_TITLE=${NOROM_TITLE:-$MAIN_TITLE}
launch /nonexistent/rom.bin
shot 24-no-rom-error
if [ -n "${EXTRAS:-}" ]; then
    # Tooltips that show the real key binding.
    hover $(pt $OPEN_ROM); sleep 2.5; snap 26-open-rom-tooltip
    # Another strategy (GUF1, no ledger): gated controls disabled, with the profile tooltips.
    MAIN_TITLE=${OTHER_TITLE:?}
    launch "${OTHER_ROM:?}"
    c $(pt $RUN); sleep 3; tab $TAB_ENGINE; shot 27-other-strategy
    hover $(pt $KEY_CYCLE); sleep 2.5; snap 28-other-strategy-key-cycle-tooltip
    hover $(pt $USE_ENGINE); sleep 2.5; snap 29-other-strategy-use-engine-tooltip
fi
pkill -x eec-ui
