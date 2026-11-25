//! The health verdict of a run, read from the machine by its kind (EEC-V build plan V2b): the
//! problems eec-run reports and every proof asserts against.

use crate::cpu::{Cpu, CpuKind};

/// Interrupt entries taken so far, by the counters of the machine's kind: the 8061's eight
/// levels (`CpuStats.interrupts`) or the 8065's forty priorities (`Stats65.interrupts`, D4).
pub fn interrupts_taken(cpu: &Cpu) -> u64 {
    match (cpu.kind(), cpu.bus.x65.as_deref()) {
        (CpuKind::I8065, Some(x)) => x.stats.interrupts.iter().sum(),
        _ => cpu.stats.interrupts.iter().sum(),
    }
}

/// The run's health problems, in this order: `illegal-opcode`, `watchdog-reset`,
/// `lso-log-truncated`, `no-watchdog-kicks`, `no-interrupts`, and on an 8065 `hlos-entered` (its
/// DUCE's limp-home countdown ran out). Empty is healthy.
pub fn verdict(cpu: &Cpu) -> Vec<&'static str> {
    let mut problems = Vec::new();
    if cpu.stats.illegal > 0 {
        problems.push("illegal-opcode");
    }
    if cpu.stats.watchdog_resets > 0 {
        problems.push("watchdog-reset");
    }
    if cpu.bus.periph.lso_log_truncated_at.is_some() {
        problems.push("lso-log-truncated");
    }
    if cpu.bus.periph.watchdog_kicks == 0 {
        problems.push("no-watchdog-kicks");
    }
    if interrupts_taken(cpu) == 0 {
        problems.push("no-interrupts");
    }
    if cpu.bus.x65.as_deref().is_some_and(|x| x.hlos.entries > 0) {
        problems.push("hlos-entered");
    }
    problems
}
