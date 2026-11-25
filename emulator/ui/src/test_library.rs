//! The repository's ledgers for the UI's unit tests, read at run time (test binaries are not
//! shipped, so they may name the source tree). Nothing is compiled into the app.

use crate::machine::Machine;
use eec_emu::ledger::{Registry, StrategyLedger};
use std::path::Path;
use std::sync::OnceLock;

/// The repository's ledger folder, loaded once with [`Registry::load_dir`].
#[cfg(test)]
pub fn library() -> &'static std::sync::Arc<Registry> {
    static REG: OnceLock<std::sync::Arc<Registry>> = OnceLock::new();
    REG.get_or_init(|| {
        let dir = eec_emu::library::repo_folder_from(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("the repository's ledger folder");
        Registry::load_dir(&dir).unwrap_or_else(|rs| panic!("{}", rs.iter().map(|r| r.to_string()).collect::<String>()))
    })
}

/// The GUFB ledger of [`library`].
#[cfg(test)]
pub fn gufb() -> &'static std::sync::Arc<StrategyLedger> {
    library().ledgers.iter().find(|l| l.strategy == "GUFB").expect("the GUFB ledger")
}

/// The text of the GUFB ledger file and the bytes of its code signature.
#[cfg(test)]
pub fn gufb_files() -> (String, Vec<u8>) {
    let p = Path::new(&gufb().source);
    (std::fs::read_to_string(p).expect("the GUFB ledger file"), std::fs::read(p.with_file_name("code.sig")).expect("the GUFB code signature"))
}

/// A machine that matches images against [`library`], as the app does once its library folders
/// are loaded.
#[cfg(test)]
pub fn machine() -> Machine {
    Machine::with_registry(library().clone())
}
