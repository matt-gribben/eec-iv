//! A ROM as opened, and how its strategy file was found (the identity card).

use super::*;

/// A ROM image held in memory (never written anywhere; Ford images are copyright).
pub struct Rom {
    pub path: Option<PathBuf>,
    pub name: String,
    pub image: Vec<u8>,
}

impl Rom {
    pub fn from_path(path: PathBuf) -> Result<Rom, String> {
        let name = path.file_name().map_or_else(|| path.display().to_string(), |f| f.to_string_lossy().into_owned());
        let image = eec_emu::bounded::read_file(&path, eec_emu::bounded::MAX_IMAGE_BYTES).map_err(|e| format!("Can't open {name}: {}", io_cause(&e)))?;
        Ok(Rom::from_bytes(Some(path), image))
    }

    pub fn from_bytes(path: Option<PathBuf>, image: Vec<u8>) -> Rom {
        let name = path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".into());
        Rom { path, name, image }
    }
}

/// A file error in plain words ("file not found", not "No such file or directory (os error 2)").
pub fn io_cause(e: &std::io::Error) -> String {
    use std::io::ErrorKind as K;
    match e.kind() {
        K::NotFound => "file not found".into(),
        K::PermissionDenied => "permission denied".into(),
        K::IsADirectory => "it is a folder".into(),
        K::InvalidData => "unreadable data".into(),
        k => k.to_string(),
    }
}

/// How the loaded image's strategy file was found: the identity card's Ledger row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedgerState {
    /// No strategy file.
    None,
    /// A file beside the ROM that matches it.
    Beside,
    /// A library folder's (or the index's) file of the image's strategy.
    Library,
    /// Written beside the ROM by this open.
    Written,
    /// Made for this open, its folder not writable: it lasts this session.
    Memory,
    /// A file beside the ROM that does not match it (it is not used).
    Mismatch,
    /// A file beside the ROM that extends a strategy the app does not hold.
    Orphan,
}

/// What the lookup for the loaded image found ([`library::locate`], then what this open wrote).
#[derive(Clone, Debug)]
pub struct Found {
    pub located: Located,
    pub state: LedgerState,
    /// The file that decided the state (beside the ROM, in a library folder, the one that does
    /// not match, the one written); for [`LedgerState::Memory`], the folder that could not be
    /// written.
    pub path: Option<PathBuf>,
    /// The image's sha256 (64 lower-case hex digits): which member it is.
    pub sha256: String,
}

impl Default for Found {
    fn default() -> Found {
        Found { located: Located::Unknown, state: LedgerState::None, path: None, sha256: String::new() }
    }
}

impl Found {
    pub(super) fn of(located: Located) -> Found {
        let state = match located.state() {
            "beside" => LedgerState::Beside,
            "library" => LedgerState::Library,
            "mismatch" => LedgerState::Mismatch,
            "orphan" => LedgerState::Orphan,
            _ => LedgerState::None,
        };
        let path = located.source().map(PathBuf::from);
        Found { located, state, path, sha256: String::new() }
    }

    /// The ledger file beside the ROM that gave the strategy, if one did.
    pub(super) fn beside_file(&self) -> Option<&Path> {
        match &self.located {
            Located::Beside { path, .. } | Located::BesideGroup { path, .. } => Some(path),
            _ => None,
        }
    }
}
