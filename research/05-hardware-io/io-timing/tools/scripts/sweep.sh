#!/bin/zsh
# RPM sweep: one run per RPM per strategy, constant sensors (MAF/TP high), all HSI lines the strategy enables driven.
HERE=${0:A:h}
REPO=${REPO:-$HERE/../../../../..}
IOT=${OUT:?set OUT to the output directory}
X=${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR (the iotiming build)}/release/iotiming
R=$REPO/research/09-calibrations  # each image beside its ledger: <strategy folder>/roms/<file>
mkdir -p $IOT/sweep; cd $IOT/sweep
LOAD=(--ad 6:900 --ad 7:800)
for rpm in 2000 3000 4000 5000; do
  idm3=$((rpm*3/60)); idm4=$((rpm*4/60)); idm2=$((rpm*2/60))
  $X $R/58665f2f/roms/ANY1.bin --pip 0:$rpm:3 --wave 7:$idm3 --wave 2:159 --wave 5:130 $LOAD --warm 4 --secs 4 --mark 21fa --peek a6 > sw-ANY1_$rpm.txt &
  $X $R/b35a6967/roms/X1L.bin --pip 0:$rpm:3 --wave 7:$idm3 --wave 2:159 --wave 5:130 $LOAD --warm 4 --secs 4 --mark 21d0 > sw-X1L_$rpm.txt &
  $X $R/CBAZA/roms/ZA0.BIN --pip 0:$rpm:4 --wave 7:$idm4 --wave 2:159 --wave 5:130 $LOAD --warm 4 --secs 4 --mark 224f > sw-ZA0_$rpm.txt &
  $X $R/CZAJL/roms/DZA1.bin --xtal 18 --pip 0:$rpm:4 --wave 7:$idm4 --wave 2:159 --wave 5:130 $LOAD --warm 4 --secs 4 --mark 2226 --peek aa > sw-DZA1_$rpm.txt &
  $X $R/3f861e08/roms/DC.BIN --xtal 12 --pip 0:$rpm:4 --wave 7:$idm4 --wave 2:159 $LOAD --warm 4 --secs 4 --mark 22eb > sw-DC_$rpm.txt &
  $X $R/GHAJ0/roms/ANTI.bin --pip 0:$rpm:2 --wave 2:159 --wave 7:$idm2 --wave 5:130 $LOAD --warm 4 --secs 4 --mark 2178 --peek a4 > sw-ANTI_$rpm.txt &
  wait
done
for rpm in 2000 3000 4000 5000; do
  $X $R/GUFB/roms/A9L.bin --engine dyno:$rpm:1.0 --warm 20 --secs 5 --mark 2174 > sw-A9L_$rpm.txt &
done
wait
