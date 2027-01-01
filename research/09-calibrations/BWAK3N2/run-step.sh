#!/usr/bin/env bash
# AS2. Generate only standard eec-bench requests. No ROM bytes in this repo.
set -euo pipefail
usage() {
    printf '%s\n' 'Usage: bash run-step.sh [feedback|fixed] [256|512|768] [150|350]' >&2
    exit 2
}
(( $# <= 3 )) || usage
mode=${1-feedback}
adc=${2-256}
load=${3-150}
case "$mode" in feedback|fixed) ;; *) usage ;; esac
case "$adc" in 256|512|768) ;; *) usage ;; esac
case "$load" in 150|350) ;; *) usage ;; esac
: "${BWAK3N2_ROM:?Set BWAK3N2_ROM to your unmodified compact stock R2 image}"
dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
emu="$dir/../../../emulator"
bench="$emu/target/release/eec-bench"
if [[ ! -x "$bench" ]]; then
    printf '%s\n' 'From emulator/ run: cargo build --release --locked -p eec-bench' >&2
    exit 1
fi
if [[ ! -f "$BWAK3N2_ROM" || ! -r "$BWAK3N2_ROM" ]]; then
    printf '%s\n' 'BWAK3N2_ROM is not a readable file' >&2
    exit 1
fi
jq -c --arg rom "$BWAK3N2_ROM" --arg mode "$mode" --argjson adc "$adc" --arg load "$load" \
    --rawfile profile "$dir/charge.toml" --rawfile cell "$dir/cell.toml" \
    --rawfile engine "$emu/definitions/engines/ford-duratec-3.0-24v-v6.toml" \
    --rawfile shaft "$dir/shaft.toml" '
    ($shaft | split("\n")) as $lines |
    if ($lines | map(select(.=="load_nm = 150")) | length)==1
      then . else error("unexpected shaft scenario") end |
    (.load + {path:$rom}),
    {cmd:"charge_plant",profile:$profile},
    {cmd:"charge_engine",engine:$engine,
     cell:($cell+"\n"+($lines|map(if .=="load_nm = 150" then "load_nm = "+$load else . end)|join("\n")))},
    .stimulus[], (if $mode=="feedback" then .feedback else empty end), .observe,
    (range(1;.samples+1) as $n | .sample[],
      (if $n==.after then .step + {counts:$adc} else empty end))' "$dir/experiment.json" |
"$bench" --no-ledgers |
jq -ers --arg mode "$mode" --argjson adc "$adc" --argjson load "$load" '
    if .[0].ok!=true then error("cannot load the expected compact stock R2 image")
    elif any(.[];.ok!=true) then error((map(select(.ok!=true))|first|.error)//"bench failed")
    elif .[0].identity.calibration!="0233d5ba1598f3d4" or .[0].edits!=0 or
         .[0].ledger_state!="none" or .[0].states_per_second!=8000000 or
         .[4].stop.addr!="8:0x6A74" then error("wrong stock setup or boot stop")
    elif any(.[]; (.illegal//0)!=0 or (.watchdog_resets//0)!=0 or (.rejected//0)!=0)
         then error("CPU or source failure") else . end |
    . as $all | [range(length) | select($all[.].cmd=="charge")] as $idx |
    [range(length) | select($all[.].cmd=="set_ad")] as $steps |
    if ($idx|length)!=46 or $steps!=[$idx[9]+1] or $all[$steps[0]].applied!=true
      then error("missing observation or misplaced input") else . end |
    # Match a sector by publication time, not by the raw word. Identical
    # numbers can originate from different computations of the same arm.
    INDEX($idx[] as $j | $all[$j].fill; .states|tostring) as $fills |
    [range(46) as $i | $idx[$i] as $k | $all[$k] as $c | $c.fill as $f |
      $c.shaft.sector as $sector |
      $fills[$c.shaft.latched_states|tostring] as $latched |
      if $all[$k-1].stop.by!="0:0x4FE7" or $c.publications!=$i+1 or $f.age_states!=0 or
         $f.source!="crank" or $f.reference!=5625 or
         $f.source_writer!="8:0x67A5" or ($f.source_states|type)!="number" or
         $f.source_states>$f.states or $f.source_age_states!=($f.states-$f.source_states) or
         ($i>=4 and ($sector.source_writer!="8:0x67A5" or ($sector.source_states|type)!="number" or
                     $latched.source_states!=$sector.source_states or $latched.raw!=$c.shaft.latched_raw or
                     $sector.source_states>$c.shaft.latched_states or
                     $c.shaft.latched_states>$sector.start_states or $sector.start_states>$f.states)) or
         $f.load_q15!=([$f.raw*32768/$f.reference,65535]|min|floor) or
         $f.rpm!=$f.speed_raw/4 or
         $c.feedback_active!=($mode=="feedback" and $i>=4) or
         $c.shaft.status!=(if $i<4 then "waiting" else "running" end)
        then error("unexpected write, source or shaft at sample \($i+1)") else . end |
      [$mode,$load,$adc,$c.publications,$f.states,$f.raw,$f.load_q15,$f.speed_raw,
       $f.grams_inferred,$c.shaft.latched_raw,$c.shaft.completed,$c.shaft.air_kg,
       $c.shaft.rpm,$c.shaft.status,$f.source_states,$f.source_age_states,
       $c.shaft.latched_states,$sector.start_states,$sector.source_states,
       (if $sector then $sector.start_states-$sector.source_states else null end),
       $f.speed_writer,$f.speed_states]] |
    (["mode","load_Nm","target_ad8","write","states","raw","load_q15","speed_raw",
      "inferred_g","latched_raw","sectors","completed_kg","shaft_rpm","status",
      "source_states","source_age_states","latched_states","sector_start_states","sector_source_states",
      "sector_source_age_states","speed_writer","speed_states"], .[]) | @tsv'
