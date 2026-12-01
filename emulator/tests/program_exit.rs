//! AN0 on EXIT (ABAR0, 8065): two generic fixes to the program database that EXIT's code needed
//! (`research/05-hardware-io/abar0-definition/README.md` section 1, `r-definition.md`).
//!
//! - **A branch past a ROMBANK prefix.** EXIT's helper at 8:D0BB reads its inline bytes in bank 8
//!   (`rombank 8; ldb R24,[R26++]` at 8:D0CD) or, by a `sjmp` to 8:D0D4, the same load without
//!   the prefix (in the data bank). The wide walk took the jump for a branch into the middle of
//!   an instruction and refused every task that reaches it: the task table 1:608E's entries
//!   8:2D3A and 8:AEB0 (the A/D pass and the gearbox scheduler), about 6000 instructions. The
//!   wide walk now takes the tail of a prefixed instruction as a second entry to it; the key's
//!   walk does not (keys do not change).
//! - **The call sandbox starts from the started machine.** A callee run with the base registers at
//!   0 stored through `[R82+a]` into the SFRs and came back in another bank, so the walk took EXIT's
//!   spark task 1:A22D for one that drops its return address and lost 1:A293-1:A7B5.
//! - **A word access to an odd register is RAM.** On an 8065 a word store to R95 goes to 0x0194
//!   under the word-direct rule; it is not a write of R94. Counted as one, it made EXIT's RAM
//!   base registers R82-R9C pointers, and some 3000 references through them unresolved.
mod common;

use eec_emu::identity;
use eec_emu::program::{loc_of, Program, XrefKind};

fn exit() -> Option<Program> {
    let rom = common::required("ABAR0/roms/EXIT.bin")?;
    let cpu = eec_emu::machine_with_rom(&rom).unwrap();
    let map = identity::code_map(&cpu.bus);
    Some(Program::build(&cpu.bus, &map))
}

#[test]
fn the_tasks_past_a_rombank_prefix_are_walked() {
    let Some(p) = exit() else { return };
    for entry in [0x2D3A, 0xAEB0] {
        assert!(!p.functions_at(loc_of(Some(8), entry)).is_empty(), "task 8:{entry:04X} is reached");
    }
    // The prefixed load and its tail: both are reached code.
    assert!(!p.functions_at(loc_of(Some(8), 0xD0CD)).is_empty());
    assert!(!p.functions_at(loc_of(Some(8), 0xD0D4)).is_empty());
    // The spark task's body after its calls (1:A293 on, the inline curve arguments at 1:A2FF).
    assert!(!p.functions_at(loc_of(Some(1), 0xA293)).is_empty());
    assert!(!p.functions_at(loc_of(Some(1), 0xA6A3)).is_empty());
    // The gearbox scheduler's shift solenoid writer (8:BFBB, r-transmission.md section 5).
    assert!(!p.functions_at(loc_of(Some(8), 0xBFBB)).is_empty());
}

#[test]
fn exits_ram_base_registers_resolve() {
    let Some(p) = exit() else { return };
    // Set once at 8:22AB-8:22E2 (README section 1).
    for (reg, value) in [(0x82u8, 0x0280u16), (0x8A, 0x0880), (0x92, 0x1180), (0x94, 0x1280), (0x9C, 0x1680)] {
        assert_eq!(p.base(reg).map(|b| b.value), Some(value), "R{reg:02x}");
    }
    // The range code byte [R94+e9] = 0x1269 is written by the range task (8:3595-8:35E4).
    let writes = p.xrefs_to(0x1269, 1).iter().filter(|x| x.kind == XrefKind::Write).count();
    assert!(writes > 0, "0x1269 has a resolved writer");
}
