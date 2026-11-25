#!/bin/sh
# Re-takes every run log in ../runs/ on the current eec-bench (build it first:
# cargo build --release -p eec-bench in emulator/). Run from this folder.
set -e
python3 koeo_raw.py koeo_raw_idm0 60 wave7=0
python3 koeo_raw.py koeo_raw_idm2000 60 wave7=2000
python3 koeo_raw.py koeo_raw_idm3000 60 wave7=3000
python3 koeo_raw.py koeo_raw_idm3700 60 wave7=3700
python3 koeo_raw.py koeo_raw_idm3800 60 wave7=3800
python3 koeo_raw.py koeo_raw_idm3900 60 wave7=3900
python3 koeo_raw.py koeo_raw_idm4000 60 wave7=4000
python3 koeo_raw.py koeo_raw_idm5000 60 wave7=5000
for v in 200 427 429 558 559 700 900; do python3 koeo_raw.py koeo_ad11_$v 20 wave7=0 ad11=$v; done
python3 sess.py koeo_bench bench koeo
python3 koeo_var.py koeo_occ_no_fp 'occ_outputs=["edf", "fan2", "hedf", "evr", "canp"]'
python3 koeo_var.py koeo_occ_no_edf 'occ_outputs=["fp", "fan2", "hedf", "evr", "canp"]'
python3 koeo_var.py koeo_occ_no_fan2 'occ_outputs=["fp", "edf", "hedf", "evr", "canp"]'
python3 koeo_var.py koeo_occ_no_hedf 'occ_outputs=["fp", "edf", "fan2", "evr", "canp"]'
python3 koeo_var.py koeo_occ_no_evr 'occ_outputs=["fp", "edf", "fan2", "hedf", "canp"]'
python3 koeo_var.py koeo_occ_no_canp 'occ_outputs=["fp", "edf", "fan2", "hedf", "evr"]'
python3 koeo_var.py koeo_no_idm 'koeo_idm_low_states=1200'
python3 koeo_var.py koeo_idm_dai 'koeo_idm_half_period_states=1310400' 'koeo_idm_low_states=320'
python3 koeo_var.py koeo_ac_high 'koeo_hsi_low=[]'
python3 koeo_var.py koeo_no_fpm 'fpm_ad_counts=[480, 480]'
python3 koeo_var.py koeo_fpm_high 'fpm_ad_counts=[1000, 1000]'
python3 koeo_var.py koeo_bp_slow 'bp_half_period_states=24000'
python3 koeo_var.py koeo_bp_fast 'bp_half_period_states=14000'
python3 koeo_var.py koeo_nds_512 ad10=512
python3 koeo_var.py koeo_tp_280 ad7=280
python3 koeo_var.py koeo_maf_60 ad6=60
python3 koeo_var.py koeo_evp_512 ad12=512
python3 koeo_engine.py
python3 pw.py
python3 inj.py
python3 ego.py 700 11
python3 ego.py 700 4
python3 eng1.py eng_hot_start 60
python3 idle.py idle_neutral
python3 revlimit.py revlimit_neutral
python3 key_on_engine.py
# idle_neutral_rest_low.log was taken with the ledger's [plant.ignition] idm_inverted removed.
