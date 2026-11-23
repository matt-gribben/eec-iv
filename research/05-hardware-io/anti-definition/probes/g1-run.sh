#!/bin/sh
# g1: run eec-bench on ANTI with a script; compact output
B=emulator/target/release/eec-bench
ROM=research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin
exec $B $ROM --script "$1"
