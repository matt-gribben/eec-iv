//! The ledger written beside a ROM (`docs/plans/ledger-beside-rom.md` U4, ledger-format.md
//! §14.12): a base ledger from the image's bytes, a group-style file for 8065 code, and an
//! extends ledger when the library knows the strategy. Every test copies its image into a temp
//! folder first; nothing is written into the repository.

mod common;

use eec_emu::identity::{self, CodeSignature};
use eec_emu::ledger::{Capability, ExtendsFile, LedgerMatch, Registry, StrategyGroup, StrategyLedger, StrategyRef, Where};
use eec_emu::library::{base_ledger, write_beside, write_ledger_for, Form, RegistryLibrary, WriteError};
use std::path::{Path, PathBuf};

/// A temp folder, removed on drop (its mode restored first, so a read-only one goes too).
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let p = std::env::temp_dir().join(format!("eec-writer-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }

    /// Copies the corpus image `rel` into the folder as `name`; `None` without the corpus.
    fn copy(&self, rel: &str, name: &str) -> Option<(PathBuf, Vec<u8>)> {
        let bytes = common::rom(rel)?;
        let to = self.0.join(name);
        std::fs::write(&to, &bytes).unwrap();
        Some((to, bytes))
    }

    /// The names of the files in the folder, sorted.
    fn files(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The identity-golden.tsv row of `rel`: (key, calibration).
fn golden(rel: &str) -> (String, String) {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/identity-golden.tsv")).unwrap();
    let row = text.lines().map(|l| l.split('\t').collect::<Vec<_>>()).find(|f| f[0] == rel).unwrap_or_else(|| panic!("{rel} is not in the golden file"));
    (format!("v{}-{}", row[1], row[2]), row[3].to_string())
}

/// Reads a written base ledger back as the loader reads a file beside a ROM.
fn reload(path: &Path) -> StrategyLedger {
    let text = std::fs::read_to_string(path).unwrap();
    let sig = std::fs::read(sig_path(path)).unwrap_or_default();
    StrategyLedger::parse_with(&text, &path.display().to_string(), &sig, Where::Beside).unwrap_or_else(|r| panic!("{r}\n{text}"))
}

/// `S.code.sig` beside `S.ledger.toml`.
fn sig_path(ledger: &Path) -> PathBuf {
    let name = ledger.file_name().unwrap().to_string_lossy().replace(".ledger.toml", ".code.sig");
    ledger.with_file_name(name)
}

fn walk(image: &[u8]) -> (eec_emu::Cpu, identity::CodeMap, identity::Identity) {
    let cpu = eec_emu::machine_with_rom(image).unwrap();
    let map = identity::code_map(&cpu.bus);
    let id = identity::identify_with(&cpu.bus, &map);
    (cpu, map, id)
}

#[test]
fn round_trip_public_image_in_temp() {
    let t = TempDir::new("a9p");
    let Some((rom, bytes)) = t.copy("d444a58c/roms/A9P.BIN", "A9P.BIN") else { return };
    let w = write_ledger_for(&rom, &bytes, &RegistryLibrary(Registry::empty()), false).unwrap();
    assert_eq!((w.form, w.path.clone()), (Form::Base, t.0.join("A9P.ledger.toml")));
    assert_eq!(t.files(), ["A9P.BIN", "A9P.code.sig", "A9P.ledger.toml"]);
    let l = reload(&w.path);
    let (key, calibration) = golden("d444a58c/roms/A9P.BIN");
    assert_eq!(l.key.to_string(), key);
    assert_eq!((l.strategy.as_str(), l.short_name.as_str()), ("d444a58c", "d444a58c"), "the key's first 8 hex digits");
    let m = l.reference_member();
    assert_eq!((m.image.as_str(), m.size, m.sha256.as_deref(), m.calibration.as_str(), m.definition_checked), ("A9P.BIN", bytes.len() as u64, Some(eec_emu::sha256::hex(&bytes).as_str()), calibration.as_str(), false));
    assert!(Capability::ALL.iter().all(|c| !l.profile.has(*c)), "capabilities = []");
    let sig = CodeSignature::from_bytes(&std::fs::read(sig_path(&w.path)).unwrap()).expect("the code.sig decodes");
    assert_eq!((sig.key, sig.name.as_str()), (l.key, l.strategy.as_str()));
    let app = &l.description.applications[0];
    assert_eq!((app.id.as_str(), app.summary.as_str()), ("all", "UNKNOWN"));
    assert_eq!(l.description.feature("processor").and_then(|f| f.v.as_deref()), Some("8061"));
    assert_eq!(l.description.feature("banks").and_then(|f| f.v.as_deref()), Some("1 (56 KB image)"));
    assert_eq!(l.description.feature("checksum").and_then(|f| f.v.as_deref()), Some("2000-9ffe @7826 sums to zero"), "the catalogue's A9P checksum");
    assert!(l.description.feature("ignition").is_none(), "no portable pattern finds the ignition selector");
    let reg = Registry::from_ledgers(vec![l]);
    let (cpu, map, id) = walk(&bytes);
    assert!(matches!(reg.match_image(&cpu.bus, &map, &id), LedgerMatch::Verified(_)));
}

#[test]
fn round_trip_gufb_image_as_base() {
    let t = TempDir::new("gufb-base");
    let Some((rom, bytes)) = t.copy("GUFB/roms/A9L.bin", "A9L.bin") else { return };
    let w = write_ledger_for(&rom, &bytes, &RegistryLibrary(common::library()), true).unwrap();
    assert_eq!(w.form, Form::Base, "force_base");
    let l = reload(&w.path);
    assert_eq!(l.key, common::gufb_key());
    let written = CodeSignature::from_bytes(&std::fs::read(sig_path(&w.path)).unwrap()).unwrap();
    let repo = common::gufb_signature();
    assert_eq!((written.key, &written.entries), (repo.key, &repo.entries), "the same walk as GUFB/code.sig");
    assert_eq!((written.name.as_str(), repo.name.as_str()), ("2c550ab8", "GUFB"), "only the name differs");
}

#[test]
fn extends_for_a_known_key() {
    let t = TempDir::new("extends");
    let Some((rom, bytes)) = t.copy("GUFB/roms/A9L.bin", "A9L-copy.bin") else { return };
    let w = write_ledger_for(&rom, &bytes, &RegistryLibrary(common::library()), false).unwrap();
    assert_eq!((w.form, t.files()), (Form::Extends, vec!["A9L-copy.bin".to_string(), "A9L-copy.ledger.toml".into()]), "no code.sig for an extends ledger");
    let child = ExtendsFile::parse(&std::fs::read_to_string(&w.path).unwrap(), &w.path.display().to_string()).unwrap();
    assert_eq!(child.extends, common::gufb_key().to_string());
    let merged = StrategyLedger::with_parent(&child, common::gufb()).unwrap();
    assert_eq!((merged.key, &merged.profile), (common::gufb_key(), &common::gufb().profile), "GUFB's profile");
    let (_, _, id) = walk(&bytes);
    let m = merged.member_for(&bytes, &id.calibration.to_string()).unwrap();
    assert_eq!((m.id.as_str(), m.image.as_str()), ("a9l-copy", "A9L-copy.bin"));

    // A file named as a GUFB member's id gets another id, so the merge is not refused.
    let Some((rom, bytes)) = t.copy("GUFB/roms/A9M.BIN", "A9M.BIN") else { return };
    let w = write_ledger_for(&rom, &bytes, &RegistryLibrary(common::library()), false).unwrap();
    let child = ExtendsFile::parse(&std::fs::read_to_string(&w.path).unwrap(), &w.path.display().to_string()).unwrap();
    assert!(common::gufb().member("a9m").is_some());
    assert_eq!(child.members.ids(), ["a9m-2"]);
    StrategyLedger::with_parent(&child, common::gufb()).unwrap();
}

#[test]
fn unknown_image_base_ledger() {
    let t = TempDir::new("unknown");
    let Some(mut bytes) = common::a9l_image() else { return };
    // 0x3ab4 `ad3w R38,Rf4,12c` (testdata/A9L_lst.txt) becomes `ad3w R38,Rf4,12d`: reached code,
    // so the strategy key moves, and the walk is unchanged.
    assert_eq!(bytes[0x3ab4 - 0x2000..0x3ab4 - 0x2000 + 5], [0x45, 0x2c, 0x01, 0xf4, 0x38]);
    bytes[0x3ab5 - 0x2000] = 0x2d;
    let rom = t.0.join("A9X.bin");
    std::fs::write(&rom, &bytes).unwrap();
    let (_, _, id) = walk(&bytes);
    assert!(id.verdict.is_ok());
    assert_ne!(id.key(), common::gufb_key());
    let w = write_ledger_for(&rom, &bytes, &RegistryLibrary(common::library()), false).unwrap();
    assert_eq!(w.form, Form::Base, "no library ledger has the key");
    let l = reload(&w.path);
    assert_eq!(l.key, id.key());
    assert_eq!(l.strategy, id.strategy.to_string()[..8]);
}

#[test]
fn eecv_image_writes_a_group_style_file() {
    let t = TempDir::new("eecv");
    let Some((rom, bytes)) = t.copy("NGIC9/roms/12AF_NGIC9A5.256k.bin", "12AF_NGIC9A5.256k.bin") else { return };
    let w = write_ledger_for(&rom, &bytes, &RegistryLibrary(Registry::empty()), false).unwrap();
    assert_eq!((w.form, t.files()), (Form::Group, vec!["12AF_NGIC9A5.256k.bin".to_string(), "12AF_NGIC9A5.256k.group.toml".into()]), "no code.sig for 8065 code");
    let g = StrategyGroup::parse(&std::fs::read_to_string(&w.path).unwrap(), &w.path.display().to_string()).unwrap();
    let sha = eec_emu::sha256::hex(&bytes);
    assert_eq!((g.group.clone(), g.strategy.clone(), g.short_name.clone()), (format!("eecv-{}", &sha[..8]), sha[..8].to_string(), sha[..8].to_string()), "the stem is not letters and digits");
    assert_eq!((g.members.len(), g.members[0].sha256.as_str(), g.members[0].image.as_str()), (1, sha.as_str(), "12AF_NGIC9A5.256k.bin"));
    assert_eq!(g.description.feature("processor").and_then(|f| f.v.as_deref()), Some("8065"));
    let checksum = g.description.feature("checksum").and_then(|f| f.v.clone()).unwrap();
    assert!(checksum.starts_with("sums to zero under the detected bank order"), "{checksum}");

    // With the library, the group whose member has this sha256 is extended.
    let t = TempDir::new("eecv-lib");
    let Some((rom, bytes)) = t.copy("NGIC9/roms/12AF_NGIC9A5.256k.bin", "NGIC9A5.bin") else { return };
    let w = write_ledger_for(&rom, &bytes, &RegistryLibrary(common::library()), false).unwrap();
    assert_eq!((w.form, w.path.file_name().unwrap().to_str().unwrap()), (Form::Extends, "NGIC9A5.group.toml"));
    let child = ExtendsFile::parse(&std::fs::read_to_string(&w.path).unwrap(), &w.path.display().to_string()).unwrap();
    let parent = common::library().groups.iter().find(|g| g.group == "eecv-NGIC9").unwrap();
    let merged = StrategyGroup::with_parent(&child, parent).unwrap();
    assert_eq!((merged.members[0].id.as_str(), merged.members[0].sha256.as_str()), ("ngic9a5", sha.as_str()));
}

#[test]
fn nothing_written_for_a_bad_verdict_or_unloadable_image() {
    let t = TempDir::new("bad");
    for (name, bytes) in [("FF.bin", vec![0xFF; 0x8000]), ("one.bin", vec![0x00]), ("empty.bin", Vec::new())] {
        let rom = t.0.join(name);
        std::fs::write(&rom, &bytes).unwrap();
        let e = write_ledger_for(&rom, &bytes, &RegistryLibrary(Registry::empty()), false).unwrap_err();
        assert!(!e.is_empty(), "{name}");
        assert!(base_ledger(&bytes, name).is_err(), "{name}");
    }
    assert_eq!(t.files(), ["FF.bin", "empty.bin", "one.bin"], "nothing written");
    let e = base_ledger(&[0xFF; 0x8000], "FF.bin").unwrap_err();
    assert!(e.contains("identity verdict is not ok"), "{e}");
}

#[test]
fn never_overwrites() {
    let t = TempDir::new("overwrite");
    let Some((rom, bytes)) = t.copy("d444a58c/roms/A9P.BIN", "A9P.BIN") else { return };
    let lt = base_ledger(&bytes, "A9P.BIN").unwrap();
    // A code.sig alone already there: nothing is written, the ledger included.
    std::fs::write(t.0.join("A9P.code.sig"), b"mine").unwrap();
    assert_eq!(write_beside(&rom, &lt), Err(WriteError::Exists(t.0.join("A9P.code.sig"))));
    assert_eq!((t.files(), std::fs::read(t.0.join("A9P.code.sig")).unwrap()), (vec!["A9P.BIN".to_string(), "A9P.code.sig".into()], b"mine".to_vec()));
    std::fs::remove_file(t.0.join("A9P.code.sig")).unwrap();
    let first = write_beside(&rom, &lt).unwrap();
    let text = std::fs::read_to_string(&first).unwrap();
    assert_eq!(write_beside(&rom, &lt), Err(WriteError::Exists(first.clone())));
    let e = write_ledger_for(&rom, &bytes, &RegistryLibrary(Registry::empty()), true).unwrap_err();
    assert_eq!(e, format!("a ledger is already beside the image: {}", first.display()));
    assert_eq!(std::fs::read_to_string(&first).unwrap(), text, "unchanged");
}

#[test]
fn shared_ledger_of_another_strategy_is_passed_over() {
    // A9L in a folder whose ledger.toml is A9P's (d444a58c): that file does not match the image,
    // so the image's own file is written. With GUFB's ledger.toml (and its code.sig) there, it
    // matches.
    let t = TempDir::new("shared");
    let Some((rom, bytes)) = t.copy("GUFB/roms/A9L.bin", "A9L.bin") else { return };
    std::fs::copy(common::corpus().join("d444a58c/ledger.toml"), t.0.join("ledger.toml")).unwrap();
    let w = write_ledger_for(&rom, &bytes, &RegistryLibrary(Registry::empty()), false).unwrap();
    assert_eq!((w.form, w.path), (Form::Base, t.0.join("A9L.ledger.toml")));
    let t = TempDir::new("shared-gufb");
    let Some((rom, bytes)) = t.copy("GUFB/roms/A9L.bin", "A9L.bin") else { return };
    std::fs::copy(common::corpus().join("GUFB/ledger.toml"), t.0.join("ledger.toml")).unwrap();
    std::fs::copy(common::corpus().join("GUFB/code.sig"), t.0.join("code.sig")).unwrap();
    let e = write_ledger_for(&rom, &bytes, &RegistryLibrary(Registry::empty()), false).unwrap_err();
    assert_eq!(e, format!("a ledger is already beside the image: {}", t.0.join("ledger.toml").display()));
    // A repository image: its strategy folder's ledger is beside it (`roms/../ledger.toml`).
    let repo = common::corpus().join("GUFB/roms/A9L.bin");
    let e = write_ledger_for(&repo, &bytes, &RegistryLibrary(Registry::empty()), false).unwrap_err();
    assert!(e.starts_with("a ledger is already beside the image: ") && e.ends_with("GUFB/ledger.toml"), "{e}");
}

#[test]
fn read_only_folder_is_reported() {
    use std::os::unix::fs::PermissionsExt;
    let t = TempDir::new("readonly");
    let Some((rom, bytes)) = t.copy("d444a58c/roms/A9P.BIN", "A9P.BIN") else { return };
    std::fs::set_permissions(&t.0, std::fs::Permissions::from_mode(0o555)).unwrap();
    // Running as root, the mode does not stop a write: nothing to test.
    if std::fs::write(t.0.join("probe"), b"").is_ok() {
        return;
    }
    let lt = base_ledger(&bytes, "A9P.BIN").unwrap();
    assert_eq!(write_beside(&rom, &lt), Err(WriteError::ReadOnly(t.0.clone())));
    let e = write_ledger_for(&rom, &bytes, &RegistryLibrary(Registry::empty()), false).unwrap_err();
    assert_eq!(e, format!("cannot write beside the image: {} is read-only", t.0.display()));
    assert_eq!(t.files(), ["A9P.BIN"]);
}

#[test]
fn lookups_feature_names_the_hooks() {
    let Some(bytes) = common::a9l_image() else { return };
    let lt = base_ledger(&bytes, "A9L.bin").unwrap();
    let l = StrategyLedger::parse_with(&lt.text, "A9L.ledger.toml", lt.sig.as_deref().unwrap(), Where::Beside).unwrap();
    let v = l.description.feature("lookups").and_then(|f| f.v.clone()).unwrap();
    // The A9L listing's UTabLookUp (0x36ea, `ml3b R36,R34,R33`), and the two function searches.
    let (cpu, _, _) = walk(&bytes);
    let h = eec_emu::tables::find_hooks(&cpu.bus);
    let (table, byte_fn, word_fn) = (h.table.unwrap(), h.byte_fn.unwrap(), h.word_fn.unwrap());
    assert_eq!(table.pc, 0x36ea);
    assert_eq!(
        v,
        format!(
            "2-D table routine at 0x36EA (table R38, columns R34, row R33, column R31); byte function search at 0x{:04X} (function R{:x}, input R{:x}); word function search at 0x{:04X} (function R{:x}, input R{:x})",
            byte_fn.entry, byte_fn.ptr, byte_fn.input, word_fn.entry, word_fn.ptr, word_fn.input
        )
    );
    // The commented call sites: 0x43b2 (`ldzbw R34,4`; `ad3w R38,Rfc,32a`) and 0x4557
    // (`UTabLu16`, an entry that falls into the routine).
    assert!(lt.text.contains("# call at 0x43B2 to 0x36EA: table from `ad3w R38,Rfc,32a`, ncols = 4\n"), "{}", lt.text);
    assert!(lt.text.contains("# call at 0x4557 to 0x36DB: table from `ad3w R38,Rfc,172`, ncols = 10\n"), "{}", lt.text);
    assert!(lt.text.contains("# call at 0x49E2 to 0x36EA: a table in RAM at 0x0040, ncols = 2\n"), "`ldw R38,40`: the KAM cells");
    assert!(!lt.text.lines().any(|l| l.starts_with("[table.")), "only comments: a table is not an entry until someone defines it");
}

#[test]
fn group_style_base_is_named_by_a_plain_stem() {
    let Some(bytes) = common::rom("NGIC9/roms/12AF_NGIC9A5.256k.bin") else { return };
    let lt = base_ledger(&bytes, "NGIC9A5.bin").unwrap();
    let g = StrategyGroup::parse(&lt.text, "NGIC9A5.group.toml").unwrap();
    assert_eq!((lt.form, lt.file_name(), lt.sig_name(), g.short_name.as_str()), (Form::Group, "NGIC9A5.group.toml".to_string(), None, "NGIC9A5"));
    let _ = StrategyRef::Group(&g);
}

/// Every member image of the repository's ledgers and groups gives a base ledger (or group-style
/// file) that loads with no refusal, keyed as its library ledger is. (An 8061 image whose identity
/// verdict is not ok would get nothing; the repository has none, P3M being 8065 code.)
#[test]
fn every_corpus_image_gives_a_loadable_base_ledger() {
    if !common::corpus().is_dir() {
        return;
    }
    let lib = common::library();
    let mut images: Vec<(String, Option<String>)> = lib.ledgers.iter().flat_map(|l| l.members.iter().map(|m| (common::member_path(&l.source, &m.image), Some(l.key.to_string())))).collect();
    images.extend(lib.groups.iter().flat_map(|g| g.members.iter().map(|m| (common::member_path(&g.source, &m.image), None))));
    assert!(images.len() >= 164, "{}", images.len());
    let check = |(rel, key): &(String, Option<String>)| {
        let bytes = common::rom(rel).unwrap();
        let name = rel.rsplit('/').next().unwrap();
        let lt = base_ledger(&bytes, name).unwrap_or_else(|e| panic!("{rel}: {e}"));
        match lt.form {
            Form::Group => {
                let g = StrategyGroup::parse(&lt.text, &lt.file_name()).unwrap_or_else(|r| panic!("{rel}: {r}\n{}", lt.text));
                assert_eq!(g.members[0].sha256, eec_emu::sha256::hex(&bytes), "{rel}");
            }
            _ => {
                let l = StrategyLedger::parse_with(&lt.text, &lt.file_name(), lt.sig.as_deref().unwrap(), Where::Beside).unwrap_or_else(|r| panic!("{rel}: {r}\n{}", lt.text));
                assert_eq!(Some(l.key.to_string()), *key, "{rel}");
            }
        }
    };
    let n = images.len().div_ceil(8);
    std::thread::scope(|sc| {
        for chunk in images.chunks(n) {
            sc.spawn(move || chunk.iter().for_each(check));
        }
    });
}

/// The commented call list gives a constant only for a load of an immediate (`ldzbw R34,2`),
/// never for an instruction that changes the register by a constant: with 0x49DB
/// `ldzbw R34,2` patched to `an2b R34,2` (the same length), the 0x49E2 call's column count is
/// no longer a constant.
#[test]
fn only_an_immediate_load_is_a_constant() {
    let Some(mut bytes) = common::a9l_image() else { return };
    assert_eq!(bytes[0x49db - 0x2000..0x49db - 0x2000 + 3], [0xad, 0x02, 0x34]);
    bytes[0x49db - 0x2000] = 0x71;
    let lt = base_ledger(&bytes, "A9X.bin").unwrap();
    let line = lt.text.lines().find(|l| l.starts_with("# call at 0x49E2 ")).unwrap_or_else(|| panic!("{}", lt.text));
    assert_eq!(line, "# call at 0x49E2 to 0x36EA: a table in RAM at 0x0040, columns not a constant");
}

/// P3M is 8065 code in a single-bank image, and its scheme-3 key is the P3MA stub's: with the
/// library it gets an extends ledger of P3MA (matched by key whatever the verdict), and with no
/// library a group-style base file.
#[test]
fn p3m_extends_its_stub_or_gets_a_group_style_file() {
    let t = TempDir::new("p3m");
    let Some((rom, bytes)) = t.copy("P3MA/roms/P3M.bin", "P3M.bin") else { return };
    let w = write_ledger_for(&rom, &bytes, &RegistryLibrary(common::library()), false).unwrap();
    assert_eq!((w.form, w.path.file_name().unwrap().to_str().unwrap()), (Form::Extends, "P3M.ledger.toml"));
    let child = ExtendsFile::parse(&std::fs::read_to_string(&w.path).unwrap(), &w.path.display().to_string()).unwrap();
    let p3ma = common::library().ledgers.iter().find(|l| l.strategy == "P3MA").unwrap();
    assert_eq!(StrategyLedger::with_parent(&child, p3ma).unwrap().key, p3ma.key);
    std::fs::remove_file(&w.path).unwrap();
    let w = write_ledger_for(&rom, &bytes, &RegistryLibrary(Registry::empty()), false).unwrap();
    assert_eq!((w.form, w.path.file_name().unwrap().to_str().unwrap()), (Form::Group, "P3M.group.toml"));
    let g = StrategyGroup::parse(&std::fs::read_to_string(&w.path).unwrap(), "P3M.group.toml").unwrap();
    assert_eq!((g.short_name.as_str(), g.description.feature("processor").and_then(|f| f.v.as_deref())), ("P3M", Some("8065 code in a 56 KB single-bank image")));
}
