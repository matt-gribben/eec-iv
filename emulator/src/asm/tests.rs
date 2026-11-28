use super::*;
use crate::decode::{decode, decode_8065};

fn bytes(src: &str) -> Vec<u8> {
    match assemble_str(src) {
        Ok(p) => p.to_bin(),
        Err(e) => panic!("{src}: {}", e.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("; ")),
    }
}

fn errors(src: &str) -> Vec<AsmErrorKind> {
    assemble_str(src).expect_err(src).into_iter().map(|e| e.kind).collect()
}

/// Assemble one instruction at 0x2000 and check its bytes, then that the decoder reads them
/// back as the same instruction (printed as assembler text).
fn check(cpu: u16, src: &str, want: &[u8]) {
    let got = bytes(&format!(".cpu {cpu}\n{src}"));
    assert_eq!(got, want, "{src}");
    let ins = if cpu == 8065 { decode_8065(0x2000, |a| got[(a - 0x2000) as usize]) } else { decode(0x2000, |a| got[(a - 0x2000) as usize]) };
    assert_eq!(ins.len as usize, got.len(), "{src}");
    let text = ins.asm(&got).expect("exact text");
    assert_eq!(bytes(&format!(".cpu {cpu}\n{text}")), want, "{src} printed as {text}");
}

#[test]
fn encodes_each_mode() {
    check(8061, "ldw R30,R32", &[0xA0, 0x32, 0x30]);
    check(8061, "ldw R30,#0x1234", &[0xA1, 0x34, 0x12, 0x30]);
    check(8061, "ldb R30,#-1", &[0xB1, 0xFF, 0x30]);
    check(8061, "ldw R30,[R32]", &[0xA2, 0x32, 0x30]);
    check(8061, "ldw R30,@R32", &[0xA2, 0x32, 0x30]);
    check(8061, "ldb R30,[R22++]", &[0xB2, 0x23, 0x30]);
    check(8061, "ldb R30,[R22]+", &[0xB2, 0x23, 0x30]);
    check(8061, "ldw R30,[R22-0x5a]", &[0xA3, 0x22, 0xA6, 0x30]);
    check(8061, "ldw R30,[R22+0xffa6]", &[0xA3, 0x22, 0xA6, 0x30]);
    check(8061, "ldw R30,[R22+4]:l", &[0xA3, 0x23, 0x04, 0x00, 0x30]);
    check(8061, "ldw R30,[R0+0x1234]", &[0xA3, 0x01, 0x34, 0x12, 0x30]);
    check(8061, "ldw R30,0x1234[R0]", &[0xA3, 0x01, 0x34, 0x12, 0x30]);
    check(8061, "ldzbw R30,#0x80", &[0xAD, 0x80, 0x30]);
}

#[test]
fn encodes_each_group() {
    check(8061, "ad3w R1c,R1e,R20", &[0x44, 0x20, 0x1E, 0x1C]);
    check(8061, "ml3b R30,R32,#3", &[0x5D, 0x03, 0x32, 0x30]);
    check(8061, "sml2w R30,R32", &[0xFE, 0x6C, 0x32, 0x30]);
    check(8061, "sdivw R30,R32", &[0xFE, 0x8C, 0x32, 0x30]);
    check(8061, "xorb R30,R31", &[0x94, 0x31, 0x30]);
    check(8061, "xrw R30,R32", &[0x84, 0x32, 0x30]);
    check(8061, "adcw R30,#1", &[0xA5, 0x01, 0x00, 0x30]);
    check(8061, "stw R30,[R32]", &[0xC2, 0x32, 0x30]);
    check(8061, "stb R30,[R0+0x10]", &[0xC7, 0x00, 0x10, 0x30]);
    check(8061, "push #0x1234", &[0xC9, 0x34, 0x12]);
    check(8061, "pop R30", &[0xCC, 0x30]);
    check(8061, "clrw R30", &[0x01, 0x30]);
    check(8061, "incb R31", &[0x17, 0x31]);
    check(8061, "shlw R30,#5", &[0x09, 0x05, 0x30]);
    check(8061, "shlw R30,R31", &[0x09, 0x31, 0x30]);
    check(8061, "shrdw R30,#0xf", &[0x0C, 0x0F, 0x30]);
    check(8061, "norm R34,R30", &[0x0F, 0x34, 0x30]);
    check(8061, "skip", &[0x00]);
    check(8061, "reti", &[0xF1]);
    check(8065, "retei", &[0xF1]);
    check(8065, "bank3", &[0xFD]);
}

#[test]
fn encodes_branches() {
    check(8061, "sjmp .", &[0x27, 0xFE]);
    check(8061, "scall 0x2400", &[0x2B, 0xFE]);
    check(8061, "jb B3,R30,.", &[0x3B, 0x30, 0xFD]);
    check(8061, "jnb R30,3,.", &[0x33, 0x30, 0xFD]);
    check(8061, "djnz R30,.", &[0xE0, 0x30, 0xFD]);
    check(8061, "jump 0x3000", &[0xE7, 0xFD, 0x0F]);
    check(8061, "call 0x2000", &[0xEF, 0xFD, 0xFF]);
    check(8061, "je 0x2081", &[0xDF, 0x7F]);
    check(8065, "callalt 0x2000", &[0xFE, 0xEF, 0xFC, 0xFF]);
    check(8065, "calla 0x2000", &[0xFE, 0xEF, 0xFC, 0xFF]);
    check(8065, "pushalt R30", &[0xFE, 0xC8, 0x30]);
    check(8065, "rombank 1 call 0x2000", &[0x10, 0x01, 0xEF, 0xFB, 0xFF]);
    // Forward reference.
    assert_eq!(bytes("jne over\nnop\nover: ret"), [0xD7, 0x01, 0xFF, 0xF0]);
    // A ROMBANK on its own line is the same prefix.
    assert_eq!(bytes(".cpu 8065\nrombank 1\ncall 0x2000"), [0x10, 0x01, 0xEF, 0xFB, 0xFF]);
}

/// SWMAN p. 3-70 (JB), software examples: `5000: 38 0A 1C  JB0 IOSTAT,DEST_8` and
/// `5003: 3D 05 19  JB5 FLAG,DEST_8`, with `DEST_8` at ^501F, IOSTAT 0x0A and FLAG 0x05 (from the
/// machine code beside them).
#[test]
fn matches_the_software_manual_examples() {
    let p = assemble_str(".org 0x5000\njb B0,R0a,dest_8\njb B5,R05,dest_8\n.org 0x501f\ndest_8:").unwrap();
    assert_eq!(p.to_bin(), [0x38, 0x0A, 0x1C, 0x3D, 0x05, 0x19]);
}

#[test]
fn index_form_grows_with_a_forward_label() {
    // `near` is in register space: short. `far` is in the ROM: long, which moves `far` itself.
    let p = assemble_str("ldw R30,[R0+near]\nldw R30,[R0+far]\nnop\nfar: ret\nnear = 0x40").unwrap();
    assert_eq!(p.to_bin(), [0xA3, 0x00, 0x40, 0x30, 0xA3, 0x01, 0x0A, 0x20, 0x30, 0xFF, 0xF0]);
    assert_eq!(p.symbols["far"], 0x200A);
}

#[test]
fn directives() {
    assert_eq!(bytes(".byte 1, \"ab\", -1\n.word 0x1234, lo(0x5678)"), [1, b'a', b'b', 0xFF, 0x34, 0x12, 0x78, 0x00]);
    assert_eq!(bytes(".asciz \"hi\"\n.fill 3\n.fill 2, 0\n.align 8\n.byte 9"), [b'h', b'i', 0, 0xFF, 0xFF, 0xFF, 0, 0, 9]);
    assert_eq!(bytes(".reg acc, R30\nx = 2\n.equ y, x * 3\nldw acc,#y"), [0xA1, 0x06, 0x00, 0x30]);
    let p = assemble_str(".org 0x3000\nstart: .word start, end - start\nend:").unwrap();
    assert_eq!(p.extent(), Some((0x3000, 0x3003)));
    assert_eq!(p.to_bin(), [0x00, 0x30, 0x04, 0x00]);
    let img = assemble_str(".org 0x2004\n.byte 7").unwrap().to_image().unwrap();
    assert_eq!((img.len(), img[4], img[0]), (0xE000, 7, 0xFF));
    assert_eq!(assemble_str(".org 0x100\n.byte 7").unwrap().to_image(), Err(ImageError::BelowRom(0x100)));
}

#[test]
fn reports_errors() {
    use encode::{FormError as F, ValueError as V};
    assert!(matches!(errors("sjmp 0x3000")[..], [AsmErrorKind::Value(V::BranchOutOfRange { .. })]));
    assert!(matches!(errors("ldw R30,#0x10000")[..], [AsmErrorKind::Value(V::OutOfRange { .. })]));
    assert!(matches!(errors("ldw R30,[R22+0x100]:s")[..], [AsmErrorKind::Value(V::OutOfRange { .. })]));
    assert_eq!(errors("jump nowhere"), [AsmErrorKind::Eval(EvalError::Undefined("nowhere".into()))]);
    assert_eq!(errors("a: nop\na: nop"), [AsmErrorKind::Duplicate("a".into())]);
    assert_eq!(errors("ldw R30,[R33]"), [AsmErrorKind::Parse(ParseError::OddPointer(0x33))]);
    assert!(matches!(errors("bank0")[..], [AsmErrorKind::Form(F::NotOnCpu { .. })]));
    assert!(matches!(errors("callalt 0x2000")[..], [AsmErrorKind::Form(F::NotOnCpu { .. })]));
    assert!(matches!(errors("stw R30,#1")[..], [AsmErrorKind::Form(F::BadOperands { .. })]));
    assert!(matches!(errors("pop #1")[..], [AsmErrorKind::Form(F::BadOperands { .. })]));
    assert_eq!(errors("shlw R30,R3"), [AsmErrorKind::Form(F::CountRegister(3))]);
    assert_eq!(errors("frob R30"), [AsmErrorKind::Form(F::UnknownMnemonic("frob".into()))]);
    assert_eq!(errors("sldw R30,R32"), [AsmErrorKind::Form(F::UnknownMnemonic("sldw".into()))]);
    assert_eq!(errors(".org 0x2000\nnop\n.org 0x2000\nnop"), [AsmErrorKind::Overlap(0x2000)]);
    assert_eq!(errors(".org 0xffff\nldw R30,R32"), [AsmErrorKind::AddressOverflow(0x10002)]);
    assert_eq!(errors("nop\n.cpu 8065"), [AsmErrorKind::CpuChanged]);
    assert!(matches!(errors(".include \"x.s\"")[..], [AsmErrorKind::Include { .. }]));
    // Every error is reported, each with its line.
    let e = assemble_str("nop\nfrob\nnop\njump nowhere").unwrap_err();
    assert_eq!(e.iter().map(|e| e.line).collect::<Vec<_>>(), [2, 4]);
    assert_eq!(e[0].to_string(), "<source>:2: unknown mnemonic `frob`");
}

#[test]
fn includes_and_incbin() {
    let mut files = HashMap::from([
        (PathBuf::from("dir/consts.s"), b"K = 5\n.include \"more.s\"\n".to_vec()),
        (PathBuf::from("dir/more.s"), b"L = 6\n".to_vec()),
        (PathBuf::from("dir/w.bin"), vec![1, 2, 3]),
    ]);
    let mut load = |p: &Path| files.remove(p).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "missing"));
    let p = assemble_source(Path::new("dir/main.s"), ".include \"consts.s\"\n.byte K, L\n.incbin \"w.bin\"", &mut load).unwrap();
    assert_eq!(p.to_bin(), [5, 6, 1, 2, 3]);
    // Self-include stops at the depth limit.
    let mut again = |_: &Path| Ok(b".include \"a.s\"\n".to_vec());
    let e = assemble_source(Path::new("a.s"), ".include \"a.s\"", &mut again).unwrap_err();
    assert_eq!(e[0].kind, AsmErrorKind::IncludeDepth);
}

#[test]
fn listing() {
    let p = assemble_str("start: ldw R30,#1 ; one\n.fill 10").unwrap();
    let text = p.listing_text();
    assert!(text.starts_with("2000  a1 01 00 30"), "{text}");
    assert!(text.contains("+2"), "{text}");
}
