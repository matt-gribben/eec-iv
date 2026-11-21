#!/bin/bash
# Regenerate every headless run cited in ../ANY1.md sections 8 and 9 and in
# research/09-calibrations/58665f2f/ledger-draft.toml.
# usage: any1_runs.sh BIN_DIR OUT_DIR
#   BIN_DIR holds any1run and fdump built from this folder (see README.md); OUT_DIR receives one
#   log per run, each starting with the command that produced it. Images are named relative to
#   edisscan::ROOT (research/09-calibrations/roms/public).
set -e
B=$1; O=$2; mkdir -p "$O"
A=eec-iv/eecanalyzer/ANY1
IMG="$(cd "$(dirname "$0")/../../../09-calibrations/roms/public" && pwd)/$A/ANY1.bin"
# Engine running: STI open and HSI4 (A/C) low, so the strategy is not in self-test (hsi=e7 grounds
# STI and puts it in self-test: it re-initialises from 0x44AE and never closes the loop).
RUNHSI="hsi=ef"
# poke=... arguments adding D (decimal) to every byte of LEN bytes at ADDR (hex)
pokes() { od -An -tu1 -j $((0x$1 - 0x2000)) -N "$2" "$IMG" | tr -s ' ' '\n' | grep -v '^$' |
  awk -v b=$((0x$1)) -v d="$3" '{printf "poke=%x:%x ", b + NR - 1, ($1 + d) % 256}'; }
run() { local name=$1; shift; { echo "# any1run $*"; "$B/any1run" "$@"; } > "$O/$name.txt"; }
KAD="ad=1:200 ad=2:200 ad=3:100 ad=4:20 ad=6:10 ad=7:b0 ad=8:8c ad=9:268 ad=10:100 ad=11:20 ad=12:60"
BENCH="hsi=e7 occ=3:100:30:84:02 fpm=930:3:7 freq=7:2000"
# spark word: 0x0258 holds the quarter-degree spark, 0x0358 does not
run spark_word $A/ANY1.bin 3 rpm=0.3:2500 samp=0258:sw samp=0358:sw samp=00a6:w every=0.5 hso from=2.5
# ECT/ACT: Rab follows ad8, Rac follows ad9; crank fuel follows ad8 only
run ectact_swap_a $A/ANY1.bin 3 ad=8:300 ad=9:080 rpm=0.5:800 samp=00ab:sb samp=00ac:sb every=1
run ectact_swap_b $A/ANY1.bin 3 ad=8:080 ad=9:300 rpm=0.5:800 samp=00ab:sb samp=00ac:sb every=1
for p in "8:300 9:100" "8:100 9:300" "8:100 9:100" "8:300 9:300"; do set -- $p
  run crank_pw_ad${1%%:*}_${1##*:}_ad${2%%:*}_${2##*:} $A/ANY1.bin 3 ad=$1 ad=$2 rpm=0.5:200 hso from=1.5; done
# key-on: pump prime 1 s, MIL on until running; pump back on with PIP
run keyon_outputs $A/ANY1.bin 12 lso from=0
run start_outputs $A/ANY1.bin 12 rpm=1:200,2.5:800 lso from=0
# crank pattern and SAW at 200 rpm
run crank_200 $A/ANY1.bin 5 rpm=0.5:200 $KAD $RUNHSI hso from=0.5 samp=00e2:xb samp=00a6:w every=0.5
# KOEO: default inputs (STI grounded only), then the passing bench, then the bench less one item
run koeo_default $A/ANY1.bin 60 hsi=f7 stob=7
run koeo_pass $A/ANY1.bin 12 kam=5 $KAD $BENCH stob=7
run koeo_no_occ $A/ANY1.bin 12 kam=5 $KAD hsi=e7 fpm=930:3:7 freq=7:2000 stob=7
run koeo_no_fpm $A/ANY1.bin 12 kam=5 $KAD hsi=e7 occ=3:100:30:84:02 freq=7:2000 stob=7
run koeo_no_idm $A/ANY1.bin 12 kam=5 $KAD hsi=e7 occ=3:100:30:84:02 fpm=930:3:7 stob=7
run koeo_idm_1k $A/ANY1.bin 12 kam=5 $KAD hsi=e7 occ=3:100:30:84:02 fpm=930:3:7 freq=7:1000 stob=7
run koeo_ac_on $A/ANY1.bin 12 kam=5 $KAD hsi=f7 occ=3:100:30:84:02 fpm=930:3:7 freq=7:2000 stob=7
run koeo_ad10_200 $A/ANY1.bin 12 kam=5 $KAD ad=10:200 $BENCH stob=7
run koeo_maf_7b $A/ANY1.bin 12 kam=5 $KAD ad=6:7b $BENCH stob=7
run koeo_port930_02 $A/ANY1.bin 12 kam=5 $KAD $BENCH port=930:02 stob=7
run koeo_bp_wave $A/ANY1.bin 12 kam=5 $KAD $BENCH freq=2:159 stob=7
# KOER: STI grounded with the engine running (scripted plant at a fixed 800 rpm, so no goose and no
# ISC response): VIP_flags R2A, engine ID, then the codes
run koer $A/ANY1.bin 130 kam=5 rpm=0.3:200,1.5:800 $KAD ad=6:a0 hsi=e7 freq=7:300 stob=7 samp=002a:xb samp=00a6:w every=5
# STO also on HSO 9 (5 ms cells)
run koeo_sto_hso9 $A/ANY1.bin 12 kam=5 $KAD $BENCH hso from=8
# VSS on HSI5: 0x0288 follows the frequency
for f in 20 40 80; do run vss_$f $A/ANY1.bin 6 rpm=0.3:1500 $KAD $RUNHSI freq=5:$f samp=0288:w every=5; done
# BP: HSI2 period lands in 0x012C, Bp (0x070F) does not follow it ([0xC2FA] = 0: inferred BP)
for f in 159 120; do run bp_$f $A/ANY1.bin 6 rpm=0.3:1500 $KAD $RUNHSI freq=2:$f samp=012c:w samp=012a:b samp=070f:b every=5; done
# HSO command loaders (which code sets each channel), manual ANY1 and automatic LAG0
run hso_loaders_any1 $A/ANY1.bin 4 rpm=0.3:2500 ad=8:8c ad=9:268 ad=7:b0 cam from=3
run hso_loaders_lag0 $A/LAG0.bin 30 rpm=0.3:1800 $KAD ad=7:140 ad=6:180 $RUNHSI freq=5:80 cam from=1
# fuel pulse width = (2 x [0x035C] + [0x030E]) x 2.4 us at steady state
for r in 1500 2500 3000; do run pw_$r $A/ANY1.bin 10 rpm=0.3:$r $KAD ad=6:100 $RUNHSI samp=035c:w samp=035e:w samp=030e:w every=1 hso from=9; done
# table and function lookups with their callers
run lookups_1500 $A/ANY1.bin 6 rpm=0.3:1500 ad=8:100 ad=9:180 ad=6:180 lookups from=3
# closed loop: open-loop flag R98.2, Wrmego Ref.2 and the timers after a hot start (ECT 0x8C counts)
run closed_loop $A/ANY1.bin 40 rpm=0.3:200,1.5:1500 $KAD ad=6:a0 ad=7:c0 $RUNHSI freq=7:300 \
  samp=0098:xb samp=00ef:xb samp=00aa:sb samp=00c0:b samp=00d0:sb samp=0360:w samp=0362:w every=2.5
# bank pairing: both EGOs switch until 30 s, then EGO1 (ad11) held lean-reading high and EGO2 (ad4) low
EGO=""; for i in $(seq 0 119); do t=$(echo "1.5 + $i * 0.25" | bc)
  if [ $((i % 2)) = 0 ]; then EGO="$EGO adt=$t:11:380 adt=$t:4:380"; else EGO="$EGO adt=$t:11:040 adt=$t:4:040"; fi; done
run ego_pairing $A/ANY1.bin 50 rpm=0.3:200,1.5:1500 $KAD ad=6:a0 ad=7:c0 $RUNHSI freq=7:300 $EGO \
  adt=31.5:11:380 adt=31.5:4:040 samp=0098:xb samp=00ef:xb samp=0360:w samp=0362:w samp=035c:w samp=035e:w every=2.5
# spark tables: +4 counts on every cell of each table at 2500 rpm part throttle (ad7 0x180), after closed loop
SPK="rpm=0.3:200,1.5:2500 $KAD ad=6:180 ad=7:180 $RUNHSI freq=7:300 samp=0258:sw samp=0153:b every=5"
run spark_ref $A/ANY1.bin 30 $SPK
run spark_poke_D09E $A/ANY1.bin 30 $SPK $(pokes D09E 80 4)
run spark_poke_D0EE $A/ANY1.bin 30 $SPK $(pokes D0EE 80 4)
run spark_poke_D13E $A/ANY1.bin 30 $SPK $(pokes D13E 80 4)
# fuel tables: +8 counts on every cell of the open-loop and startup tables, open loop at 1500 rpm
FUEL="rpm=0.3:200,1.5:1500 $KAD ad=6:a0 ad=7:c0 $RUNHSI freq=7:300 samp=0360:w samp=00c0:b samp=0348:w every=4"
run fuel_ref $A/ANY1.bin 12 $FUEL
run fuel_poke_C958 $A/ANY1.bin 12 $FUEL $(pokes C958 80 8)
run fuel_poke_C908 $A/ANY1.bin 12 $FUEL $(pokes C908 80 8)
# closed-loop load windows and their timer 0x015C (1/8 s): both EGOs switch throughout; load step at 30 s
pokesi() { od -An -tu1 -j $((0x$2 - 0x2000)) -N "$3" "$(dirname "$IMG")/$1.bin" | tr -s ' ' '\n' | grep -v '^$' |
  awk -v b=$((0x$2)) -v d="$4" '{printf "poke=%x:%x ", b + NR - 1, ($1 + d) % 256}'; }
EGO2=""; for i in $(seq 0 239); do t=$(echo "1.5 + $i * 0.25" | bc)
  if [ $((i % 2)) = 0 ]; then EGO2="$EGO2 adt=$t:11:380 adt=$t:4:380"; else EGO2="$EGO2 adt=$t:11:040 adt=$t:4:040"; fi; done
HL="rpm=0.3:200,1.5:2500 $KAD ad=6:a0 ad=7:c0 $RUNHSI freq=7:300 $EGO2 samp=0098:xb samp=00e5:xb samp=015c:b samp=0348:w samp=0344:w every=2"
HLF="samp=0024:xb samp=0026:xb samp=0027:xb samp=0029:xb samp=015e:b samp=0124:b samp=00a9:b samp=00ce:w"
# Re5.6 (Perload against fn 0xC78C of RPM, and R26.2), as calibrated
run hltmr_step $A/ANY1.bin 60 $HL adt=30:6:300 adt=30:7:280 wr=015c
run hltmr_flags $A/ANY1.bin 60 $HL adt=30:6:300 adt=30:7:280 $HLF
# Re5.7 (Perload against fn 0xC770 of ECT) with the function poked flat to 30000
run hltmr_c770 $A/ANY1.bin 60 $HL adt=30:6:300 adt=30:7:280 poke=c772:30 poke=c773:75 poke=c776:30 poke=c777:75
# Re5.5 (Load at or below fn 0xC7A8, Ra9 >= [0xC563], 0x0124 >= [0xC562]) opened by pokes, limit [0xC506] = 40
run hltmr_c7a8 $A/ANY1.bin 60 $HL adt=30:6:300 adt=30:7:280 $HLF poke=c7aa:ff poke=c7ab:ff poke=c7ae:ff poke=c7af:ff poke=c562:10 poke=c563:00 poke=c506:28
# Ra9 follows VSS
for f in 40 80; do run ra9_vss_$f $A/ANY1.bin 6 rpm=0.3:1500 $KAD $RUNHSI freq=5:$f samp=00a9:b samp=0288:w every=1; done
# open-loop lambda multiplier fn 0xC7F4 (ACT) poked from 64 to 32
run fuel_ref_c7f4_32 $A/ANY1.bin 12 $FUEL poke=c7f5:20 poke=c7f7:20
run fuel_poke_C958_c7f4_32 $A/ANY1.bin 12 $FUEL poke=c7f5:20 poke=c7f7:20 $(pokes C958 80 8)
# spark base table D09E against the lug load fn 0xCF78: ANY1 (fn 0) at light load, LAG0 at light and part load
L="rpm=0.3:200,1.5:2500 $KAD ad=6:0c0 ad=7:180 $RUNHSI freq=7:300 samp=0258:sw samp=0153:b samp=0344:w every=5"
run any1_spark_ref_maf0c0 $A/ANY1.bin 30 $L
run any1_spark_D09E_maf0c0 $A/ANY1.bin 30 $L $(pokes D09E 80 4)
for mf in 0c0 180; do
  L="rpm=0.3:200,1.5:2500 $KAD ad=6:$mf ad=7:180 $RUNHSI freq=7:300 freq=5:80 samp=0258:sw samp=0153:b samp=0344:w every=5"
  run lag0_spark_ref_maf$mf $A/LAG0.bin 30 $L
  run lag0_spark_D09E_maf$mf $A/LAG0.bin 30 $L $(pokesi LAG0 D09E 80 4); done
# EGR type [0xD4B2]: 2 (all 8) skips the KOEO EGR check and zeroes 0x0228; 0 and 1 select the code sets
for v in 00 01; do
  run koeo_egrtype_$v $A/ANY1.bin 12 kam=5 $KAD $BENCH stob=7 poke=d4b2:$v samp=00dc:xb samp=00e6:xb samp=0114:w every=4
  run koeo_egrtype_${v}_evp300 $A/ANY1.bin 12 kam=5 $KAD ad=12:300 $BENCH stob=7 poke=d4b2:$v samp=00dc:xb samp=00e6:xb samp=0114:w every=4; done
run koeo_egrtype_02 $A/ANY1.bin 12 kam=5 $KAD $BENCH stob=7 samp=00dc:xb samp=00e6:xb samp=0114:w every=4
run egr_run $A/ANY1.bin 40 rpm=0.3:200,1.5:2500 $KAD ad=6:180 ad=7:180 $RUNHSI freq=7:300 freq=5:80 samp=0228:w samp=00dc:xb samp=0046:xb every=5 lso lsomask=04 from=20
# KOEO with no bench, long enough for the whole slow output (about 250 s)
run koeo_default_long $A/ANY1.bin 330 hsi=f7 stob=7
# spark-word stores of the other native strategies (wr= names the PC that writes each candidate)
E=eec-iv/eecanalyzer
run sparkword_anti $E/GHAJ0/ANTI.bin 4 pips=2 rpm=0.3:2500 ad=6:200 freq=2:159 wr=0238 wr=0338 samp=0238:sw samp=0338:sw every=1
run sparkword_vet1 $E/VET1/VET1.BIN 4 pips=3 rpm=0.3:2500 wr=023c wr=033c samp=023c:sw samp=033c:sw every=1
run sparkword_t4j1 $E/CZAW0/T4J1.BIN 4 pips=3 rpm=0.3:2500 wr=0554 wr=0654 samp=0554:sw samp=0654:sw every=1
run sparkword_w4d2 $E/CZAW0/W4D2.bin 4 pips=3 rpm=0.3:2500 wr=0554 wr=0654 samp=0554:sw samp=0654:sw every=1
run sparkword_dza1 $E/CZAJL/DZA1.bin 4 pips=4 rpm=0.3:1250 wr=0468 wr=0568 samp=0468:sw samp=0568:sw every=1
echo "logs in $O"
