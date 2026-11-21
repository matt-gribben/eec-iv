#!/bin/zsh
# Main profiling runs. Each log's first line is the exact command line.
HERE=${0:A:h}
REPO=${REPO:-$HERE/../../../../..}
IOT=${OUT:?set OUT to the output directory}
X=${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR (the iotiming build)}/release/iotiming
R=$REPO/research/09-calibrations/roms/public/eec-iv
mkdir -p $IOT; cd $IOT
LOAD="--ad 6:900 --ad 7:800"
$X $R/openeec-A9L/A9L.bin --engine idle --warm 20 --secs 10 --mark 2174 > sw-A9L_idle.txt &
$X $R/openeec-A9L/A9L.bin --engine dyno:6000:1.0 --warm 20 --secs 10 --mark 2174 > sw-A9L_load6000.txt &
$X $R/openeec-A9L/A9L.bin --engine dyno:6000:1.0 --warm 20 --secs 10 --mark 2174 --rising > sw-A9L_load6000_rising.txt &
$X $R/eecanalyzer/ANY1/ANY1.bin --pip 0:800:3 --wave 7:40 --wave 2:159 --warm 4 --secs 8 --mark 21fa --peek a6 > sw-ANY1_idle.txt &
$X $R/eecanalyzer/ANY1/ANY1.bin --pip 0:6000:3 --wave 7:300 --wave 2:159 --wave 5:130 $=LOAD --warm 4 --secs 8 --mark 21fa --peek a6 > sw-ANY1_load6000.txt &
$X $R/openeec-X1L/X1L.bin --pip 0:800:3 --wave 7:40 --wave 2:159 --warm 4 --secs 8 --mark 21d0 > sw-X1L_idle.txt &
$X $R/openeec-X1L/X1L.bin --pip 0:6000:3 --wave 7:300 --wave 2:159 --wave 5:130 $=LOAD --warm 4 --secs 8 --mark 21d0 > sw-X1L_load6000.txt &
$X $R/eecanalyzer/CBAZA/ZA0.BIN --pip 0:700:4 --wave 7:47 --wave 2:159 --warm 4 --secs 8 --mark 224f > sw-ZA0_idle.txt &
wait
$X $R/eecanalyzer/CBAZA/ZA0.BIN --pip 0:6000:4 --wave 7:400 --wave 2:159 --wave 5:130 $=LOAD --warm 4 --secs 8 --mark 224f > sw-ZA0_load6000.txt &
$X $R/eecanalyzer/CZAJL/DZA1.bin --xtal 18 --pip 0:700:4 --wave 7:47 --wave 2:159 --warm 4 --secs 8 --mark 2226 --peek aa > sw-DZA1_idle.txt &
$X $R/eecanalyzer/CZAJL/DZA1.bin --xtal 18 --pip 0:6000:4 --wave 7:400 --wave 2:159 --wave 5:130 $=LOAD --warm 4 --secs 8 --mark 2226 --peek aa > sw-DZA1_load6000.txt &
$X $R/eecanalyzer/DC/DC.BIN --xtal 12 --pip 0:700:4 --wave 7:47 --wave 2:159 --warm 4 --secs 8 --mark 22eb > sw-DC_idle.txt &
$X $R/eecanalyzer/DC/DC.BIN --xtal 12 --pip 0:6000:4 --wave 7:400 --wave 2:159 $=LOAD --warm 4 --secs 8 --mark 22eb > sw-DC_load6000.txt &
$X $R/eecanalyzer/GHAJ0/ANTI.bin --pip 0:900:2 --wave 2:159 --wave 7:30 --warm 4 --secs 8 --mark 2178 --peek a4 > sw-ANTI_idle.txt &
$X $R/eecanalyzer/GHAJ0/ANTI.bin --pip 0:6000:2 --wave 2:159 --wave 7:200 --wave 5:130 $=LOAD --warm 4 --secs 8 --mark 2178 --peek a4 > sw-ANTI_load6000.txt &
$X $R/openeec-X1L/X1L.bin --pip 0:800:3 --wave 7:40 --wave 2:159 --warm 6 --secs 8 --mark 21d0 --dcl > sw-X1L_idle_dcl.txt 2> sw-X1L_idle_dcl.err &
wait
$X $R/eecanalyzer/CBAZA/ZA0.BIN --pip 0:700:4 --wave 7:47 --wave 2:159 --warm 6 --secs 8 --mark 224f --dcl > sw-ZA0_idle_dcl.txt 2> sw-ZA0_idle_dcl.err &
$X $R/eecanalyzer/ANY1/ANY1.bin --pip 0:800:3 --wave 7:40 --wave 2:159 --warm 6 --secs 8 --mark 21fa --dcl > sw-ANY1_idle_dcl.txt 2> sw-ANY1_idle_dcl.err &
wait
