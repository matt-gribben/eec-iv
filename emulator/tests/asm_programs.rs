//! Assembled programs on the machine (`docs/plans/assembler.md` A4): source assembled with
//! `eec_emu::asm`, loaded as an image like any ROM, classified, and run to a result in RAM.
//!
//! The start-up idioms are the ones real images use: 8061 SP at R10 and `incb R5` for the
//! watchdog (A9L); 8065 SP at R20 (`ldw R20,#0x200`) and `clrb R5` (the `sfr-0x100` homebrew
//! program run on real modules, 8:2201 and 8:231F). The 8065 image carries 40 vectors at
//! 0x2010-0x205F, which with the SP load is what the loader classifies an 8065 single-bank
//! image by (`image.rs`).
use eec_emu::asm::assemble_str;
use eec_emu::{machine_with_rom, Cpu, CpuKind};

fn load(src: &str) -> Cpu {
    let prog = assemble_str(src).unwrap_or_else(|e| panic!("{}", e.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")));
    machine_with_rom(&prog.to_image().unwrap()).unwrap()
}

fn run(cpu: &mut Cpu, steps: usize) {
    for _ in 0..steps {
        cpu.step();
    }
    assert_eq!(cpu.stats.illegal, 0);
    assert_eq!(cpu.stats.watchdog_resets, 0);
}

fn word(cpu: &Cpu, a: usize) -> u16 {
    u16::from_le_bytes([cpu.bus.mem[a], cpu.bus.mem[a + 1]])
}

/// 8061: the first 20 Fibonacci numbers through a subroutine, stored with `[Rx++]`.
#[test]
fn fibonacci_on_the_8061() {
    let mut cpu = load(
        "
        .cpu 8061
        .org 0x2000
        nop
        di
        sjmp start
        .org 0x2010
        .word irq, irq, irq, irq, irq, irq, irq, irq   ; the 8061's eight vectors
        .org 0x2020
irq:    reti
start:  ldw  R10,#0x00F0        ; stack pointer
        ldw  R3a,#0x0080        ; results
        clrw R30                ; a
        ldw  R32,#1             ; b
        ldb  R34,#20
loop:   incb R5                 ; watchdog
        scall step
        djnz R34,loop
        ldb  R44,#0xA5          ; done
done:   incb R5
        sjmp done
step:   stw  R30,[R3a++]        ; store a; (a, b) = (b, a + b)
        ad3w R36,R30,R32
        ldw  R30,R32
        ldw  R32,R36
        ret
        ",
    );
    assert_eq!(cpu.kind(), CpuKind::I8061);
    run(&mut cpu, 5_000);
    assert_eq!(cpu.bus.mem[0x44], 0xA5, "the program finished");
    let (mut a, mut b) = (0u16, 1u16);
    for i in 0..20 {
        assert_eq!(word(&cpu, 0x80 + 2 * i), a, "fib({i})");
        (a, b) = (b, a + b);
    }
}

/// 8065: a signed int8 dot product (one neuron) from tables in the ROM, with a 32-bit sum.
#[test]
fn dot_product_on_the_8065() {
    let w: [i8; 8] = [12, -7, 100, -128, 5, 0, -1, 77];
    let x: [i8; 8] = [-3, 44, 9, -2, 127, -90, 1, -60];
    let list = |v: &[i8]| v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ");
    let vectors = vec!["irq"; 40].join(", ");
    let mut cpu = load(&format!(
        "
        .cpu 8065
        .org 0x2000
        nop
        di
        sjmp start
        .org 0x2010
        .word {vectors}        ; the 8065's 40 vectors
        .org 0x2060
irq:    retei
start:  ldw   R20,#0x0200       ; stack pointer (8065)
        ldw   R3a,#weights
        ldw   R3c,#inputs
        clrw  R40               ; 32-bit sum in R40 (low) and R42 (high)
        clrw  R42
        ldb   R34,#8
dot:    clrb  R5                ; watchdog
        ldsbw R30,[R3a++]
        ldsbw R32,[R3c++]
        sml3w R36,R30,R32       ; R36:R38 = w * x
        ad2w  R40,R36
        adcw  R42,R38
        djnz  R34,dot
        ldb   R44,#0xA5         ; done
done:   clrb  R5
        sjmp  done
weights: .byte {}
inputs:  .byte {}
        ",
        list(&w),
        list(&x)
    ));
    assert_eq!(cpu.kind(), CpuKind::I8065, "classified as an 8065 single-bank image");
    run(&mut cpu, 5_000);
    assert_eq!(cpu.bus.mem[0x44], 0xA5, "the program finished");
    let want: i32 = w.iter().zip(&x).map(|(&a, &b)| a as i32 * b as i32).sum();
    let got = (word(&cpu, 0x40) as u32 | (word(&cpu, 0x42) as u32) << 16) as i32;
    assert_eq!(got, want);
}
