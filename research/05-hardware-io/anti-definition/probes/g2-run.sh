#!/bin/sh
# usage: g2-run.sh name   (runs name.jsonl, writes name.out)
S=research/05-hardware-io/anti-definition/probes
B=emulator/target/release/eec-bench
ROM=research/09-calibrations/roms/public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin
$B $ROM --script $S/$1.jsonl > $S/$1.out 2>&1
