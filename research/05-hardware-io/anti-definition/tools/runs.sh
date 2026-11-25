#!/bin/sh
# Re-takes every run log in ../runs/ on the current eec-bench (build it first:
# cargo build --release -p eec-bench in emulator/). Run from this folder.
set -e
python3 koeo_raw.py koeo_raw_default 25
for v in 200 427 429 558 559 700 900; do python3 koeo_raw.py koeo_ad11_$v 20 ad11=$v; done
python3 sess.py koeo_bench bench koeo
python3 sess.py koeo_engine engine koeo
python3 koeo_var.py koeo_occ_no_fp 'occ_outputs=["boost", "canp"]'
python3 koeo_var.py koeo_occ_no_boost 'occ_outputs=["fp", "canp"]'
python3 koeo_var.py koeo_occ_no_canp 'occ_outputs=["fp", "boost"]'
python3 koeo_var.py koeo_no_idm 'koeo_idm_low_states=1200'
python3 koeo_var.py koeo_ac_high 'koeo_hsi_low=[]'
python3 koeo_var.py koeo_no_fpm 'fpm_ad_counts=[480, 480]'
python3 koeo_var.py koeo_fpm_high 'fpm_ad_counts=[1000, 1000]'
python3 koeo_var.py koeo_bp_90hz 'bp_half_period_states=27778'
python3 koeo_var.py koeo_maf_10 ad6=10
python3 koeo_var.py koeo_ect_40 ad8=40
python3 koeo_var.py koeo_ect_20 ad8=20
python3 koeo_var.py koeo_act_20 ad9=20
python3 duce.py
python3 pw.py
python3 eng1.py eng_hot_start 60
python3 clprobe.py cl_probe 40
python3 key_on.py
python3 fmem.py
python3 koer.py
python3 koer.py koer_engine_fpm_low "fpm_ad_counts=[480, 480]"
python3 highrpm.py 4000
python3 wot.py
python3 koeo_var.py koeo_idm_rest_low idm_inverted=false
python3 idle_var.py idle_idm_rest_low idm_inverted=false
python3 idle_var.py idle_idm_rest_high idm_inverted=true
for t in -7 5 20 40 60; do python3 cold.py cold_start_$t $t 4 > /dev/null; done
mv ../runs/cold_start_-7.log ../runs/cold_start_m7.log
