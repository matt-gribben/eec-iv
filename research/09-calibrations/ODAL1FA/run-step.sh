#!/usr/bin/env bash
# O3: one channel-1 change immediately after the eighth selected store.
# This is a diagnostic cell, not a driver, vehicle, or calibration edit.
set -euo pipefail
usage() {
    printf '%s\n' 'Usage: bash run-step.sh [fixed|feedback] [1200|3000] [16384|24576|32768] [200|400]' >&2
    exit 2
}
(( $# <= 4 )) || usage
mode=${1-feedback}
rpm=${2-3000}
target=${3-32768}
load=${4-200}
case "$mode" in feedback|fixed) ;; *) usage ;; esac
case "$rpm" in 1200|3000) ;; *) usage ;; esac
case "$target" in 16384|24576|32768) ;; *) usage ;; esac
case "$load" in 200|400) ;; *) usage ;; esac
view=${EEC_STEP_VIEW-fills}
case "$view" in fills|sectors) ;; *) printf 'Expected EEC_STEP_VIEW=fills or sectors\n' >&2; exit 2 ;; esac
: "${ODAL1FA_ROM:?Set ODAL1FA_ROM to the local original compact R6 image}"
dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
emu="$dir/../../../emulator"
bench=${EEC_BENCH:-"$emu/target/release/eec-bench"}
[[ -x "$bench" ]] || { printf '%s\n' 'Build eec-bench or set EEC_BENCH' >&2; exit 1; }
[[ -f "$ODAL1FA_ROM" && -r "$ODAL1FA_ROM" ]] || { printf '%s\n' 'Cannot read ODAL1FA_ROM' >&2; exit 1; }
args=(--arg mode "$mode" --argjson rpm "$rpm" --argjson adc "$target" --argjson load "$load")
jq -c "${args[@]}" --arg path "$ODAL1FA_ROM" --rawfile profile "$dir/charge.toml" \
    --rawfile engine "$emu/definitions/engines/ford-modular-5.4-sohc-3v.toml" \
    --rawfile cell "$dir/cell.toml" --rawfile shaft "$dir/shaft.toml" '
    ($shaft|split("\n")) as $spec |
    if ($spec|map(select(.=="load_nm = 200"))|length)!=1 then error("unexpected shaft definition") else . end |
    (.load.states_per_second*60/($rpm*4)) as $period |
    (.load+{path:$path}),{cmd:"charge_plant",profile:$profile},
    {cmd:"charge_engine",engine:$engine,cell:($cell+"\n"+($spec |
      map(if .=="load_nm = 200" then "load_nm = "+($load|tostring) else . end)|join("\n")))},
    (.stimulus[]|if .cmd=="set_pip_rpm" then .rpm=$rpm
       elif .cmd=="set_hsi_pulse" then .high_states=(7*$period)|.low_states=$period else . end),
    (if $mode=="feedback" then .feedback else empty end),.observe[1],
    {cmd:"break",addr:"0:0x5040",log:"a {states} {word[0x0302]} {word[0x0304]} {word[0x10B2]} {word[0x10B6]} {word[0x10BA]} {word[0x1352]} {word[0x0756]}"},
    {cmd:"break",addr:"0:0x506C",log:"b {states} {word[0x0750]} {R50}"},
    {cmd:"break",addr:"0:0x5071",log:"c {states} {R50}"},
    {cmd:"break",addr:"0:0x5090",log:"previous {states}"},
    {cmd:"break",addr:"0:0x50A2",log:"cap {states}"},
    {cmd:"break",addr:"0:0x50A8",log:"filtered {states}"},
    {cmd:"break",addr:"0:0x50AB",log:"d {states} {word[0x074E]} {R48}"},
    {cmd:"break",addr:"0:0x50BB",log:"alternate {states}"},
    {cmd:"break",addr:"0:0x50DC",log:"normal {states}"},
    {cmd:"break",addr:"0:0x50E1",log:"p {states} {R48} {word[0x0752]} {word[0x075A]} {word[0x075C]} {byte[0x96]} {byte[0xAA]}"},
    (range(1;65) as $n | .sample[0],{cmd:"charge"},{cmd:"inputs"},
       {cmd:"eval",expr:"word[0x10BA]"},{cmd:"eval",expr:"word[0x0186]"},
       {cmd:"eval",expr:"word[0x1354]"},{cmd:"eval",expr:"word[0x0754]"},
       {cmd:"last_writer",addr:"0x0186",len:2},
       (if $n==8 then {cmd:"set_ext",channel:1,counts:$adc} else empty end)),
    {cmd:"debug_log",last:1000}
    ' "$dir/experiment.json" |
"$bench" --no-ledgers |
jq -ers "${args[@]}" --arg view "$view" -f "$dir/check-step.jq"
