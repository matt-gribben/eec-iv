//! Where the tools find ledgers at run time (`docs/plans/ledger-beside-rom.md` D11, D16): the
//! repository folder from a subfolder or from the executable, the `EEC_LEDGERS_DIR` override,
//! and the tolerant library scan; and how a ROM finds its ledger (D4, D13, D17): beside it, in
//! the library, or through the user index.

mod common;

use eec_emu::ledger::{Registry, Strategy, StrategyLedger, StrategyRef};
use eec_emu::library::{base_ledger, default_folder_in, locate, repo_folder_from, write_beside, Index, IndexLibrary, Kind, Library, Located, RegistryLibrary, Scope, LEDGERS_ENV};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

fn repo_ledgers() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations").canonicalize().unwrap()
}

/// A temp folder, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let p = std::env::temp_dir().join(format!("eec-library-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Copies the repository's `<strategy>/ledger.toml` (and its `code.sig`) into `root/<strategy>/`.
fn copy_ledger(root: &Path, strategy: &str) {
    let from = repo_ledgers().join(strategy);
    let to = root.join(strategy);
    std::fs::create_dir_all(&to).unwrap();
    std::fs::copy(from.join("ledger.toml"), to.join("ledger.toml")).unwrap();
    if from.join("code.sig").is_file() {
        std::fs::copy(from.join("code.sig"), to.join("code.sig")).unwrap();
    }
}

#[test]
fn repo_folder_is_found_from_a_subfolder_and_from_the_exe() {
    let want = repo_ledgers();
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for start in [here.clone(), here.join("src"), here.join("bench/src"), want.join("GUFB/roms")] {
        assert_eq!(repo_folder_from(&start).map(|p| p.canonicalize().unwrap()), Some(want.clone()), "{}", start.display());
    }
    let exe = std::env::current_exe().unwrap();
    let root = want.parent().and_then(Path::parent).unwrap();
    if exe.starts_with(root) {
        assert_eq!(repo_folder_from(exe.parent().unwrap()).map(|p| p.canonicalize().unwrap()), Some(want.clone()), "from the test executable");
    }
    // A folder with no strategy folder below is not the repository's.
    let t = TempDir::new("no-repo");
    std::fs::create_dir_all(t.0.join("research/09-calibrations/empty")).unwrap();
    assert_eq!(repo_folder_from(&t.0), None);
}

#[test]
fn ledgers_env_overrides_and_empty_means_none() {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    fn env(v: Option<&'static str>) -> impl Fn(&str) -> Option<OsString> {
        move |k| if k == LEDGERS_ENV { v.map(OsString::from) } else { None }
    }
    assert_eq!(default_folder_in(env(Some("/given/folder")), std::slice::from_ref(&here)), Some(PathBuf::from("/given/folder")));
    assert_eq!(default_folder_in(env(Some("")), std::slice::from_ref(&here)), None, "an empty value means none");
    assert_eq!(default_folder_in(env(None), std::slice::from_ref(&here)).map(|p| p.canonicalize().unwrap()), Some(repo_ledgers()));
    let t = TempDir::new("env-none");
    assert_eq!(default_folder_in(env(None), std::slice::from_ref(&t.0)), None, "no repository above the start");
}

#[test]
fn scan_dirs_skips_and_reports_a_bad_file() {
    let t = TempDir::new("scan-bad");
    copy_ledger(&t.0, "GUFB");
    std::fs::create_dir_all(t.0.join("BAD")).unwrap();
    std::fs::write(t.0.join("BAD/ledger.toml"), "schema = \"ledger/1\"\n[identity\n").unwrap();
    let (reg, bad) = Registry::scan_dirs(std::slice::from_ref(&t.0));
    assert_eq!(reg.ledgers.iter().map(|l| l.strategy.as_str()).collect::<Vec<_>>(), ["GUFB"]);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(bad[0].what.ends_with("BAD/ledger.toml"), "{}", bad[0].what);
    // load_dir stays strict: the same folder refuses the call.
    assert!(Registry::load_dir(&t.0).is_err());
    // A missing root is reported, not a panic.
    let (reg, bad) = Registry::scan_dirs(&[t.0.join("missing")]);
    assert!(reg.ledgers.is_empty() && bad.len() == 1);
}

#[test]
fn scan_dirs_first_root_wins_a_shared_key() {
    let (a, b) = (TempDir::new("scan-a"), TempDir::new("scan-b"));
    copy_ledger(&a.0, "GUFB");
    copy_ledger(&b.0, "GUFB");
    copy_ledger(&b.0, "b35a6967");
    let (reg, bad) = Registry::scan_dirs(&[a.0.clone(), b.0.clone()]);
    assert_eq!(reg.ledgers.len(), 2);
    let gufb = reg.ledgers.iter().find(|l| l.strategy == "GUFB").unwrap();
    assert!(gufb.source.starts_with(a.0.to_str().unwrap()), "{}", gufb.source);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(bad[0].what.contains(b.0.to_str().unwrap()) && bad[0].to_string().contains("is also the key of"), "{}", bad[0]);
}

// ------------------------------------------------------------------ the ledger beside a ROM (U5)


/// The A9L image, or `None` without the corpus.
fn a9l() -> Option<Vec<u8>> {
    common::a9l_image()
}

/// The path of the file `locate` settled on, and its state.
fn found(l: &Located) -> (Option<String>, &'static str) {
    (l.source(), l.state())
}

/// Copies GUFB's `ledger.toml` and `code.sig` into `dir` (the ledger as `name`).
fn copy_gufb(dir: &Path, name: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::copy(repo_ledgers().join("GUFB/ledger.toml"), dir.join(name)).unwrap();
    std::fs::copy(repo_ledgers().join("GUFB/code.sig"), dir.join("code.sig")).unwrap();
}

/// The three places a ledger beside a ROM may be (D4), with an empty library: the strategy
/// folder above `roms/` (folder-checked), then the ROM's own folder's `ledger.toml`, then the
/// image's own `<stem>.ledger.toml`, each taking over from the one before when it appears.
#[test]
fn beside_file_order_is_stem_then_folder_then_roms_parent() {
    let Some(rom) = a9l() else { return };
    let empty = RegistryLibrary((Registry::empty()).clone());
    let t = TempDir::new("beside-order");
    let roms = t.0.join("GUFB/roms");
    std::fs::create_dir_all(&roms).unwrap();
    let path = roms.join("A9L.bin");
    std::fs::write(&path, &rom).unwrap();
    assert!(matches!(locate(Some(&path), &rom, &empty), Located::Unknown));
    // 3: the strategy folder's ledger.
    copy_gufb(&t.0.join("GUFB"), "ledger.toml");
    let l = locate(Some(&path), &rom, &empty);
    assert_eq!(found(&l), (Some(t.0.join("GUFB/ledger.toml").display().to_string()), "beside"));
    assert_eq!(l.ledger().unwrap().strategy, "GUFB");
    // 2: a ledger.toml in the ROM's own folder (not folder-checked: `roms` is not GUFB).
    copy_gufb(&roms, "ledger.toml");
    let l = locate(Some(&path), &rom, &empty);
    assert_eq!(found(&l), (Some(roms.join("ledger.toml").display().to_string()), "beside"));
    // 1: the image's own file.
    let lt = base_ledger(&rom, "A9L.bin").unwrap();
    write_beside(&path, &lt).unwrap();
    let l = locate(Some(&path), &rom, &empty);
    assert_eq!(found(&l), (Some(roms.join("A9L.ledger.toml").display().to_string()), "beside"));
    let ledger = l.ledger().unwrap();
    assert_eq!((ledger.strategy.as_str(), ledger.key, ledger.origin.name()), ("2c550ab8", common::gufb_key(), "beside"));
    // No path: the beside step is skipped.
    assert!(matches!(locate(None, &rom, &empty), Located::Unknown));
}

/// A shared file of another strategy is passed over and the lookup goes on to the library; the
/// image's own file that does not match stops the lookup.
#[test]
fn per_image_mismatch_stops_and_shared_mismatch_continues() {
    let Some(a9p) = common::rom("d444a58c/roms/A9P.BIN") else { return };
    let lib = RegistryLibrary((common::library()).clone());
    let t = TempDir::new("mismatch");
    let path = t.0.join("A9P.BIN");
    std::fs::write(&path, &a9p).unwrap();
    copy_gufb(&t.0, "ledger.toml");
    let l = locate(Some(&path), &a9p, &lib);
    let Located::Mismatch { path: p, reason, then } = &l else { panic!("{l:?}") };
    assert_eq!(p, &t.0.join("ledger.toml"));
    assert!(reason.contains("is the ledger of v3-2c550ab8f545f046, and the image's strategy key is v3-d444a58c98536afc"), "{reason}");
    assert!(matches!(&**then, Located::InLibrary { parent: Strategy::Ledger(l) } if l.strategy == "d444a58c"), "{then:?}");
    assert_eq!(l.state(), "mismatch");
    assert_eq!(l.ledger().map(|l| l.strategy.clone()).as_deref(), Some("d444a58c"), "the library's ledger is used");
    // With an empty library, nothing after it.
    let e = locate(Some(&path), &a9p, &RegistryLibrary((Registry::empty()).clone()));
    assert!(matches!(&e, Located::Mismatch { then, .. } if matches!(**then, Located::Unknown)), "{e:?}");
    assert!(e.ledger().is_none());
    // The image's own file: the lookup stops, even though the library knows the strategy.
    std::fs::copy(t.0.join("ledger.toml"), t.0.join("A9P.ledger.toml")).unwrap();
    let l = locate(Some(&path), &a9p, &lib);
    assert!(matches!(&l, Located::MismatchStop { path: p, .. } if p == &t.0.join("A9P.ledger.toml")), "{l:?}");
    assert!(l.ledger().is_none() && l.state() == "mismatch");
    // A per-image file that does not parse is a mismatch too.
    std::fs::write(t.0.join("A9P.ledger.toml"), "schema = \"ledger/1\"\n[identity\n").unwrap();
    assert!(matches!(locate(Some(&path), &a9p, &lib), Located::MismatchStop { .. }));
}

/// Every member image of every repository ledger and group file, loaded by its real path with an
/// empty library, finds its own ledger (or group) beside it: U1's layout works with no library.
#[test]
fn repo_images_find_their_ledger_beside() {
    if !common::corpus().is_dir() {
        return;
    }
    let reg = common::library();
    let mut jobs: Vec<(PathBuf, String)> = Vec::new();
    for l in &reg.ledgers {
        let dir = Path::new(&l.source).parent().unwrap();
        jobs.extend(l.members.iter().map(|m| (dir.join(&m.image), l.key.to_string())));
    }
    for g in &reg.groups {
        let dir = Path::new(&g.source).parent().unwrap();
        jobs.extend(g.members.iter().map(|m| (dir.join(&m.image), g.group.clone())));
    }
    assert_eq!(jobs.len(), 191, "115 EEC-IV and 76 EEC-V member images");
    let empty = RegistryLibrary((Registry::empty()).clone());
    let empty = &empty;
    let failures: Vec<String> = std::thread::scope(|s| {
        let chunks: Vec<&[(PathBuf, String)]> = jobs.chunks(jobs.len().div_ceil(8)).collect();
        let handles: Vec<_> = chunks
            .into_iter()
            .map(|chunk| {
                s.spawn(move || {
                    let mut bad = Vec::new();
                    for (path, key) in chunk {
                        let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                        let l = locate(Some(path), &bytes, empty);
                        let ok = match &l {
                            Located::Beside { ledger, .. } => &ledger.key.to_string() == key,
                            Located::BesideGroup { group, .. } => &group.group == key,
                            _ => false,
                        };
                        if !ok {
                            bad.push(format!("{}: {key}: {l:?}", path.display()));
                        }
                    }
                    bad
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The index file: lines written and read back; a missing file, and a file whose key changed,
/// are skipped, and dropped on the next save.
#[test]
fn index_round_trip_and_stale_entries_are_skipped() {
    let Some(rom) = a9l() else { return };
    let t = TempDir::new("index-round-trip");
    let index = t.0.join("app/ledger-index");
    let (a, b) = (t.0.join("a"), t.0.join("b"));
    for d in [&a, &b] {
        std::fs::create_dir_all(d).unwrap();
        std::fs::write(d.join("A9L.bin"), &rom).unwrap();
        write_beside(&d.join("A9L.bin"), &base_ledger(&rom, "A9L.bin").unwrap()).unwrap();
    }
    let key = common::gufb_key().to_string();
    let mut ix = Index::load(&index);
    assert!(ix.entries().is_empty(), "no file: empty");
    ix.record_library(common::library());
    ix.record_beside(Kind::Ledger, &key, &a.join("A9L.ledger.toml"));
    ix.record_beside(Kind::Ledger, &key, &b.join("A9L.ledger.toml"));
    ix.record_beside(Kind::Ledger, &key, &a.join("A9L.ledger.toml"));
    ix.save().unwrap();
    let text = std::fs::read_to_string(&index).unwrap();
    assert!(text.starts_with("# eec-emu ledger index 1\n"), "{text}");
    let back = Index::load(&index);
    assert_eq!(back.entries(), ix.entries());
    let lib_lines = back.entries().iter().filter(|e| e.scope == Scope::Library).count();
    assert_eq!(lib_lines, common::library().ledgers.len());
    // The EEC-V groups are ledgers since EEC-V V3c: NGIC9's line is a ledger line under its key.
    let ngic9_key = common::library().ledgers.iter().find(|l| l.strategy == "NGIC9").unwrap().key.to_string();
    let ngic9 = back.entries().iter().find(|e| e.key == ngic9_key).unwrap();
    assert_eq!(ngic9.kind, Kind::Ledger);
    let beside: Vec<&Path> = back.entries().iter().filter(|e| e.scope == Scope::Beside).map(|e| e.path.as_path()).collect();
    let canon = |p: PathBuf| p.canonicalize().unwrap();
    assert_eq!(beside, [canon(b.join("A9L.ledger.toml")), canon(a.join("A9L.ledger.toml"))], "one line per file, the last recorded last");
    // Stale: one file gone, the other now another strategy's.
    std::fs::remove_file(a.join("A9L.ledger.toml")).unwrap();
    let other = std::fs::read_to_string(b.join("A9L.ledger.toml")).unwrap().replace(&key, "v3-0000000000000001");
    std::fs::write(b.join("A9L.ledger.toml"), other).unwrap();
    let stale = Index::load(&index);
    assert_eq!(stale.entries().iter().filter(|e| e.scope == Scope::Beside).count(), 0);
    stale.save().unwrap();
    assert!(!std::fs::read_to_string(&index).unwrap().contains("A9L.ledger.toml"), "dropped on the next save");
    // A malformed line is skipped.
    std::fs::write(&index, "# eec-emu ledger index 1\nbeside\tledger\nnonsense\n").unwrap();
    assert!(Index::load(&index).entries().is_empty());
}

/// The UI's library looks in its library folders first, then in the ledgers the index records
/// beside ROMs, and never offers an extends file as a parent.
#[test]
fn index_prefers_library_then_beside_and_never_an_extends_line() {
    let Some(rom) = a9l() else { return };
    let t = TempDir::new("index-prefers");
    let key = common::gufb_key();
    // A base ledger of A9L beside a copy, recorded in the index.
    let base = t.0.join("base");
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("A9L.bin"), &rom).unwrap();
    let written = write_beside(&base.join("A9L.bin"), &base_ledger(&rom, "A9L.bin").unwrap()).unwrap();
    // An extends file of GUFB beside another copy, recorded too.
    let ext = t.0.join("ext");
    std::fs::create_dir_all(&ext).unwrap();
    std::fs::write(ext.join("A9L.bin"), &rom).unwrap();
    let x = eec_emu::library::extends_ledger(&rom, "A9L.bin", StrategyRef::Ledger(common::gufb())).unwrap();
    let xpath = write_beside(&ext.join("A9L.bin"), &x).unwrap();
    let mut ix = Index::load(&t.0.join("ledger-index"));
    ix.record_beside(Kind::Extends, &key.to_string(), &xpath);
    ix.record_beside(Kind::Ledger, &key.to_string(), &written);
    // With the repository library: the library's GUFB.
    let lib = IndexLibrary { registry: common::library().clone(), index: ix.clone() };
    assert!(std::sync::Arc::ptr_eq(&lib.by_key(key).unwrap(), common::gufb_arc()));
    assert!(matches!(lib.parent(&key.to_string()), Some(Strategy::Ledger(l)) if std::sync::Arc::ptr_eq(&l, common::gufb_arc())));
    // With no library folder: the base ledger beside the copy, never the extends file.
    let lib = IndexLibrary { registry: Registry::empty(), index: ix.clone() };
    let l = lib.by_key(key).expect("the recorded base ledger");
    assert_eq!((l.strategy.as_str(), l.extends.is_none()), ("2c550ab8", true));
    assert!(matches!(lib.parent(&key.to_string()), Some(Strategy::Ledger(p)) if std::sync::Arc::ptr_eq(&p, &l)));
    // A third copy, located through that library: the index's base ledger is its parent.
    let third = t.0.join("third/A9L.bin");
    std::fs::create_dir_all(third.parent().unwrap()).unwrap();
    std::fs::write(&third, &rom).unwrap();
    assert!(matches!(locate(Some(&third), &rom, &lib), Located::InLibrary { parent: Strategy::Ledger(p) } if std::sync::Arc::ptr_eq(&p, &l)));
    // Only the extends line: nothing.
    let mut only_ext = Index::load(&t.0.join("ledger-index-2"));
    only_ext.record_beside(Kind::Extends, &key.to_string(), &xpath);
    let lib = IndexLibrary { registry: Registry::empty(), index: only_ext };
    assert!(lib.by_key(key).is_none() && lib.parent(&key.to_string()).is_none());
    // The extends file beside its own copy, with no parent anywhere: an orphan.
    let o = locate(Some(&ext.join("A9L.bin")), &rom, &lib);
    assert_eq!(o.state(), "orphan", "{o:?}");
    assert!(o.ledger().unwrap().profile.capabilities.is_empty());
    // With the library, the same file merges with GUFB.
    let m = locate(Some(&ext.join("A9L.bin")), &rom, &RegistryLibrary((common::library()).clone()));
    assert_eq!(m.state(), "beside");
    assert_eq!(m.ledger().unwrap().profile.capabilities, common::gufb().profile.capabilities);
}

/// Since EEC-V V3c the EEC-V groups are ledgers keyed by the 8065 walk: every member image, opened
/// by its real path or as bytes with no path, finds its own ledger (by the ledger beside it, or
/// by its key in the library), and no member finds another's; the unknown-layout NGIC9N6 image
/// (no code banks) finds none.
#[test]
fn eecv_images_find_their_own_ledger_by_key() {
    if !common::corpus().is_dir() {
        return;
    }
    let reg = common::library();
    let lib = RegistryLibrary((reg).clone());
    // The EEC-V ledgers: those of the catalogue's EEC-V folders (the converted groups, and the
    // eecanalyzer import of EEC-V V3e, whose ledgers have no group alias).
    let cat = std::fs::read_to_string(common::corpus().join("roms/public/catalog.tsv")).unwrap();
    let folders: std::collections::BTreeSet<&str> = cat.lines().filter(|l| l.starts_with("eec-v\t")).filter_map(|l| l.split('\t').nth(1)?.split('/').next()).collect();
    let eecv = reg.ledgers.iter().filter(|l| Path::new(&l.source).parent().and_then(|d| d.file_name()).and_then(|n| n.to_str()).is_some_and(|n| folders.contains(n)));
    let mut n = 0;
    for l in eecv {
        let dir = Path::new(&l.source).parent().unwrap();
        for m in &l.members {
            let path = dir.join(&m.image);
            let bytes = std::fs::read(&path).unwrap();
            for rom in [Some(path.as_path()), None] {
                let found = locate(rom, &bytes, &lib);
                assert_eq!(found.strategy().map(|s| s.as_ref().key()), Some(l.key.to_string()), "{} ({:?})", m.image, rom.is_some());
            }
            n += 1;
        }
    }
    assert_eq!(n, 76);
    let n6 = common::corpus().join("roms/public/unknown-layout/pcmhacking/12ND = 9-2001 LPG Dedicated AU2 1Tonner Auto updated to 12ZE (NGIC9N6).bin");
    let bytes = std::fs::read(n6).unwrap();
    assert!(locate(None, &bytes, &lib).strategy().is_none());
}

#[test]
fn ledger_to_write_and_in_memory_follow_the_lookup() {
    use eec_emu::ledger::Origin;
    use eec_emu::library::{in_memory, ledger_to_write, Form};
    let Some(rom) = a9l() else { return };
    let lib = RegistryLibrary((common::library()).clone());
    let empty = RegistryLibrary((Registry::empty()).clone());
    let t = TempDir::new("to-write");
    let path = t.0.join("A9L.bin");
    std::fs::write(&path, &rom).unwrap();
    let base = ledger_to_write(&locate(Some(&path), &rom, &empty), &rom, "A9L.bin").unwrap().unwrap();
    assert_eq!(base.form, Form::Base);
    let ext = ledger_to_write(&locate(Some(&path), &rom, &lib), &rom, "A9L.bin").unwrap().unwrap();
    assert_eq!(ext.form, Form::Extends);
    std::fs::copy(repo_ledgers().join("d444a58c/ledger.toml"), t.0.join("ledger.toml")).unwrap();
    let after = locate(Some(&path), &rom, &lib);
    assert_eq!(after.state(), "mismatch");
    assert_eq!(ledger_to_write(&after, &rom, "A9L.bin").unwrap().unwrap().form, Form::Extends, "past a shared file of another strategy");
    assert!(ledger_to_write(&locate(Some(&repo_ledgers().join("GUFB/roms/A9L.bin")), &rom, &lib), &rom, "A9L.bin").is_none(), "a ledger beside it");

    let Strategy::Ledger(b) = in_memory(&path, &base, &empty).unwrap() else { panic!("a ledger") };
    assert_eq!((b.origin, b.short_name.as_str(), b.profile.capabilities.len()), (Origin::Memory, "2c550ab8", 0));
    assert!(b.source.ends_with("A9L.ledger.toml"), "{}", b.source);
    let Strategy::Ledger(e) = in_memory(&path, &ext, &lib).unwrap() else { panic!("a ledger") };
    assert_eq!((e.origin, e.short_name.as_str()), (Origin::Memory, "A9L"));
    assert!(e.profile.engine.is_some(), "GUFB's profile");
    assert!(!t.0.join("A9L.ledger.toml").exists(), "nothing written");
}

// ------------------------------------------------------- old beside group files (EEC-V V3c, D11)

/// A copy of NGIC9A5 in a fresh folder, with `group` (if any) as `NGIC9A5.group.toml` beside it.
fn ngic9a5_with_group(tag: &str, group: Option<&str>) -> Option<(TempDir, PathBuf, Vec<u8>)> {
    let bytes = common::rom("NGIC9/roms/12AF_NGIC9A5.256k.bin")?;
    let t = TempDir::new(tag);
    let rom = t.0.join("NGIC9A5.bin");
    std::fs::write(&rom, &bytes).unwrap();
    if let Some(g) = group {
        std::fs::write(t.0.join("NGIC9A5.group.toml"), g).unwrap();
    }
    Some((t, rom, bytes))
}

const OLD_LIBRARY_COPY: &str = "schema = \"ledger/1\"\n\n[identity]\ngroup = \"eecv-NGIC9\"\nstrategy = \"NGIC9\"\nshort_name = \"NGIC9\"\nlabel = \"FACT\"\nsrc = \"a copy\"\n";

/// An old copy of a library group beside a ROM converts on open into an extends file of the
/// ledger of the image's key (NGIC9's), and the old file is kept aside as `.group.toml.old`.
#[test]
fn old_beside_group_file_converts_on_open() {
    let Some((t, rom, bytes)) = ngic9a5_with_group("conv-matched", Some(OLD_LIBRARY_COPY)) else { return };
    let lib = RegistryLibrary((common::library()).clone());
    let (written, old) = eec_emu::library::convert_beside_group(&rom, &bytes, &lib).unwrap().expect("converted");
    assert_eq!((written.file_name().unwrap(), old.file_name().unwrap()), (std::ffi::OsStr::new("NGIC9A5.ledger.toml"), std::ffi::OsStr::new("NGIC9A5.group.toml.old")));
    assert!(!t.0.join("NGIC9A5.group.toml").exists());
    assert_eq!(std::fs::read_to_string(&old).unwrap(), OLD_LIBRARY_COPY, "the old file is kept as it was");
    let ngic9 = common::library().ledgers.iter().find(|l| l.strategy == "NGIC9").unwrap();
    let found = locate(Some(&rom), &bytes, &lib);
    assert!(matches!(found, Located::Beside { .. }), "{found:?}");
    assert_eq!(found.strategy().map(|s| s.as_ref().key()), Some(ngic9.key.to_string()));
}

/// A group-style base file the writer made before V3c for an unknown 8065 image (named by its
/// sha256), filled in by hand, converts to a base ledger with the image's key and `code.sig`:
/// the hand-filled application is kept, and the old group id is an alias that a child extends
/// file can still name.
#[test]
fn unmatched_eecv_base_file_converts_to_a_base_ledger() {
    let Some(bytes) = common::rom("NGIC9/roms/12AF_NGIC9A5.256k.bin") else { return };
    let sha8 = &eec_emu::sha256::hex(&bytes)[..8];
    let old = format!(
        "schema = \"ledger/1\"\n\n[identity]\ngroup = \"eecv-{sha8}\"\nstrategy = \"{sha8}\"\nshort_name = \"{sha8}\"\nlabel = \"FACT\"\nsrc = \"sha256\"\n\n[sources]\nS-ME = \"my notes\"\n\n[application.all]\nsummary = \"Falcon AU 4.0 (hand-filled)\"\nvehicle = {{ v = \"Ford Falcon AU\", label = \"FACT\", src = \"S-ME\" }}\n"
    );
    let Some((t, rom, bytes)) = ngic9a5_with_group("conv-unmatched", Some(&old)) else { return };
    let (written, _) = eec_emu::library::convert_beside_group(&rom, &bytes, &RegistryLibrary((Registry::empty()).clone())).unwrap().expect("converted");
    assert!(t.0.join("NGIC9A5.code.sig").is_file());
    let text = std::fs::read_to_string(&written).unwrap();
    let l = StrategyLedger::parse_with(&text, &written.display().to_string(), &std::fs::read(t.0.join("NGIC9A5.code.sig")).unwrap(), eec_emu::ledger::Where::Beside).unwrap_or_else(|r| panic!("{r}\n{text}"));
    let id = eec_emu::identity::identify(&eec_emu::machine_with_rom(&bytes).unwrap().bus);
    assert_eq!((l.key, l.aliases.clone()), (id.key(), vec![format!("eecv-{sha8}")]));
    assert_eq!(l.description.applications[0].summary, "Falcon AU 4.0 (hand-filled)", "the hand-filled application is kept");
    let reg = Registry::from_parts(vec![l], Vec::new());
    assert!(matches!(reg.strategy(&format!("eecv-{sha8}")), Some(Strategy::Ledger(_))), "the old id resolves");
}

/// Nothing is converted when the old file was already kept aside once (the group file is then
/// read as a group, as before V3c), or when a ledger is already beside the ROM: the per-image
/// ledger wins, and the group file stays untouched.
#[test]
fn converted_group_file_is_kept_aside() {
    let Some((t, rom, bytes)) = ngic9a5_with_group("conv-aside", Some(OLD_LIBRARY_COPY)) else { return };
    std::fs::write(t.0.join("NGIC9A5.group.toml.old"), "an earlier conversion").unwrap();
    let lib = RegistryLibrary((common::library()).clone());
    assert!(eec_emu::library::convert_beside_group(&rom, &bytes, &lib).unwrap().is_none());
    assert_eq!(std::fs::read_to_string(t.0.join("NGIC9A5.group.toml.old")).unwrap(), "an earlier conversion", "never overwritten");
    assert!(t.0.join("NGIC9A5.group.toml").is_file());
}

#[test]
fn ledger_beside_wins_over_group_beside() {
    let Some((t, rom, bytes)) = ngic9a5_with_group("conv-ledger-wins", Some(OLD_LIBRARY_COPY)) else { return };
    write_beside(&rom, &base_ledger(&bytes, "NGIC9A5.bin").unwrap()).unwrap();
    let lib = RegistryLibrary((Registry::empty()).clone());
    assert!(eec_emu::library::convert_beside_group(&rom, &bytes, &lib).unwrap().is_none());
    assert!(t.0.join("NGIC9A5.group.toml").is_file(), "left as it is");
    assert!(matches!(locate(Some(&rom), &bytes, &lib), Located::Beside { .. }));
}
