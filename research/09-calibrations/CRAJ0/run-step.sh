#!/usr/bin/env bash
# C2. Produce checked observations, not simulated ECU inputs from model air.
set -euo pipefail
usage() {
    printf '%s\n' 'Usage: bash run-step.sh [feedback|fixed] [1200|3000] [16384|24576|32768] [100|200|350]' >&2
    exit 2
}
(( $# <= 4 )) || usage
mode=${1-feedback}
rpm=${2-1200}
adc=${3-32768}
load=${4-200}
case "$mode" in feedback|fixed) ;; *) usage ;; esac
case "$rpm" in 1200|3000) ;; *) usage ;; esac
case "$adc" in 16384|24576|32768) ;; *) usage ;; esac
case "$load" in 100|200|350) ;; *) usage ;; esac
: "${AOL3_ROM:?Set AOL3_ROM to your unmodified full R1 image}"
dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
emu="$dir/../../../emulator"
bench=${EEC_BENCH:-"$emu/target/release/eec-bench"}
[[ -x "$bench" ]] || { printf '%s\n' 'Build eec-bench or set EEC_BENCH to its path' >&2; exit 1; }
[[ -f "$AOL3_ROM" && -r "$AOL3_ROM" ]] || { printf '%s\n' 'AOL3_ROM is not readable' >&2; exit 1; }
args=(--arg mode "$mode" --argjson adc "$adc" --argjson rpm "$rpm" --argjson load "$load")
jq -c "${args[@]}" --arg rom "$AOL3_ROM" --rawfile profile "$dir/charge.toml" \
    --rawfile engine "$emu/definitions/engines/ford-modular-4.6-dohc-4v.toml" \
    --rawfile cell "$dir/cell.toml" --rawfile shaft "$dir/shaft.toml" '
    ($shaft|split("\n")) as $lines |
    if ($lines|map(select(.=="load_nm = 200"))|length)!=1 then error("unexpected shaft scenario") else . end |
    (.load.states_per_second*60/($rpm*4)) as $period |
    (.load + {path:$rom}),
    {cmd:"charge_plant",profile:$profile},
    {cmd:"charge_engine",engine:$engine,cell:($cell+"\n"+($lines|
      map(if .=="load_nm = 200" then "load_nm = "+($load|tostring) else . end)|join("\n")))},
    (.stimulus[]|if .cmd=="set_pip_rpm" then .rpm=$rpm
      elif .cmd=="set_hsi_pulse" then .high_states=(7*$period)|.low_states=$period else . end),
    (if $mode=="feedback" then .feedback else empty end),.observe,
    (range(1;.samples+1) as $n | .sample[], (if $n==.after then .step+{counts:$adc} else empty end))
    ' "$dir/experiment.json" |
"$bench" --no-ledgers |
jq -ers "${args[@]}" -f "$dir/check-step.jq"
