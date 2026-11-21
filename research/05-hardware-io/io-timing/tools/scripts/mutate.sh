#!/bin/sh
# One-constant-at-a-time mutation of the emulator copy; each run's test log is kept.
# Usage: OUT=<work dir> mutate.sh <worker N> [ids...]   (default ids: all)
# Never point E at the repository emulator: it edits the copy in place.
S=${OUT:?set OUT to a work directory holding mut/w<N>/emulator, a copy of emulator/}
W=$1; shift
E=$S/mut/w$W/emulator
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$S/target-w$W}
mkdir -p $S/mutlogs $S/orig
for f in periph.rs cpu.rs bus65.rs; do [ -f $S/orig/$f ] || cp $S/mut/emulator/src/$f $S/orig/$f; done

apply() {
  id=$1
  case $id in
    M1)  sed -i '' 's/^pub const TIMER_PRESCALE: u32 = 12;/pub const TIMER_PRESCALE: u32 = 11;/' $E/src/periph.rs ;;
    M2)  sed -i '' 's/^pub const HSO_CAM_DEPTH: usize = 12;/pub const HSO_CAM_DEPTH: usize = 11;/' $E/src/periph.rs ;;
    M3)  sed -i '' 's/^pub const HSI_FIFO_DEPTH: usize = 11;/pub const HSI_FIFO_DEPTH: usize = 12;/' $E/src/periph.rs ;;
    M4)  sed -i '' 's/^pub const AD_STATES: u32 = 176;/pub const AD_STATES: u32 = 174;/' $E/src/periph.rs ;;
    M5)  sed -i '' 's/^pub const WATCHDOG_STATES: u64 = 49_152;/pub const WATCHDOG_STATES: u64 = 46_080;/' $E/src/periph.rs ;;
    M6)  sed -i '' 's/^pub const STATES_PER_SECOND: u64 = 5_000_000;/pub const STATES_PER_SECOND: u64 = 4_000_000;/' $E/src/periph.rs ;;
    M7)  sed -i '' 's/if self.hsi_fifo.len() >= 8 {/if self.hsi_fifo.len() >= 9 {/' $E/src/periph.rs ;;
    M8)  sed -i '' 's/time: tnow.wrapping_add(2)/time: tnow.wrapping_add(1)/' $E/src/periph.rs ;;
    M9)  sed -i '' 's/self.states += 21;/self.states += 23;/; s/self.bus.periph.tick(21);/self.bus.periph.tick(23);/' $E/src/cpu.rs ;;
    M10) sed -i '' 's/self.irq_holdoff = 3;/self.irq_holdoff = 2;/' $E/src/cpu.rs ;;
    M11) sed -i '' '610s/self.irq_holdoff = self.irq_holdoff.max(2);/self.irq_holdoff = self.irq_holdoff.max(1);/' $E/src/cpu.rs ;;
    M12) sed -i '' 's/^pub const WATCHDOG_TICK_STATES: u64 = 32 \* 256;/pub const WATCHDOG_TICK_STATES: u64 = 12 * 256;/' $E/src/bus65.rs ;;
    M13) sed -i '' 's/^pub const IOS_ALWAYS_ONE: u8 = 0xC0;/pub const IOS_ALWAYS_ONE: u8 = 0x80;/' $E/src/periph.rs ;;
    M14) sed -i '' 's/            hsi_irq_rising_only: false,/            hsi_irq_rising_only: true,/' $E/src/periph.rs ;;
    M15) sed -i '' 's/if self.hso_cam.len() >= HSO_CAM_DEPTH || self.hso_hold_cmd.is_some() {/if self.hso_cam.len() >= HSO_CAM_DEPTH {/' $E/src/periph.rs ;;
  esac
}

TESTS=""; for t in a9l_koeo a9l_listing cpu_semantics cycle_calibrated dcl_catalogue dcl_link dcl_strategies defs_files edis_a9l eec_iv_regression eec_run_gates eec_v_core eec_v_sfr100 eec_v engine_a9l ledger_catalogue ledger_format ledger_gufb routines_a9l session_a9l snapshot tables_a9l tfi_golden; do TESTS="$TESTS --test $t"; done
ids="$*"
[ -z "$ids" ] && ids="M1 M2 M3 M4 M5 M6 M7 M8 M9 M10 M11 M12 M13 M14 M15"
for id in $ids; do
  for f in periph.rs cpu.rs bus65.rs; do cp $S/orig/$f $E/src/$f; done
  apply $id
  ( cd $E && diff -u $S/orig/periph.rs src/periph.rs; diff -u $S/orig/cpu.rs src/cpu.rs; diff -u $S/orig/bus65.rs src/bus65.rs ) > $S/mutlogs/$id.diff
  if [ ! -s $S/mutlogs/$id.diff ]; then echo "$id: mutation did not apply" > $S/mutlogs/$id.log; continue; fi
  ( cd $E && cargo test -p eec-emu --release --no-fail-fast --lib --bins $TESTS 2>&1; cargo test -p eec-bench --release --no-fail-fast 2>&1 ) > $S/mutlogs/$id.log
  { echo "== $id"; grep -E "^test .* FAILED|^test result: FAILED|error\[|could not compile" $S/mutlogs/$id.log | sort -u; } >> $S/mutlogs/summary-w$W.txt
done
for f in periph.rs cpu.rs bus65.rs; do cp $S/orig/$f $E/src/$f; done
echo done >> $S/mutlogs/summary-w$W.txt
