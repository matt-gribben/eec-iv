//! Saving the edited image (`docs/plans/constants-editor.md` CE2, §7). `save_image` writes the
//! image as it stands to a file: its checksum is first fixed at the word the ledger's
//! `[checksum] fix` names, when asked and the edits changed the sum, and the net change is then
//! measured from the bytes written. [`Session::save_check`] is what a front end asks before it
//! asks the user. The front end chooses the path; the session writes it, so `eec-bench` and the UI
//! save the same bytes the same way.

use super::caledit::ByteKey;
use super::*;
use crate::ledger::ChecksumFix;
use std::path::Path;

/// What a front end shows before a save.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveCheck {
    /// The file the image was loaded from, or last saved to, as given.
    pub path: String,
    /// Whether any byte differs from that file.
    pub unsaved: bool,
    /// The ledger member whose sha256 that file has (a known stock image), if any.
    pub member: Option<String>,
    /// The image's checksum now; `None` where no rule is found (no claim either way).
    pub checksum: Option<ImageChecksum>,
    /// The word the ledger names to fix it (`[checksum] fix`), if any.
    pub fix: Option<ChecksumFix>,
}

impl SaveCheck {
    /// The sum differs from the image's at load: the module's own ROM check fails on the file
    /// unless the sum is fixed.
    pub fn sum_changed(&self) -> bool {
        self.checksum.as_ref().is_some_and(|c| c.sum_at_load.is_some_and(|s| s != c.sum))
    }
}

/// Why a save wrote nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum SaveError {
    NoImage,
    NoPath,
    /// `fix_checksum` was asked and the ledger names no `[checksum] fix` word.
    NoFixWord,
    /// The fix was refused.
    Fix(String),
    /// After the fix the sum is not the sum at load (the fix is undone).
    FixFailed { sum: Option<u16>, want: u16 },
    /// The file could not be written (nothing changed in the session).
    Write { path: String, error: String },
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::NoImage => f.write_str(NO_IMAGE),
            SaveError::NoPath => f.write_str("save_image: no path"),
            SaveError::NoFixWord => f.write_str("save_image: the strategy's ledger names no checksum word ([checksum] fix); save without fix_checksum, and the module's ROM check fails on the file"),
            SaveError::Fix(e) => write!(f, "save_image: {e}"),
            SaveError::FixFailed { sum, want } => write!(f, "save_image: after the fix the checksum is {}, not {want:#06X}; the fix is undone and nothing was written", sum.map_or_else(|| "not found".to_string(), |s| format!("{s:#06X}"))),
            SaveError::Write { path, error } => write!(f, "save_image: cannot write {path}: {error}"),
        }
    }
}

impl From<SaveError> for String {
    fn from(e: SaveError) -> String {
        e.to_string()
    }
}

/// Writes `bytes` to `file` through a temporary file beside it renamed over it, so a failed
/// write leaves the old file whole.
fn write_atomically(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let name = file.file_name().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "the path names no file"))?;
    let tmp = file.with_file_name(format!(".{}.saving-{}", name.to_string_lossy(), std::process::id()));
    let r = (|| {
        use std::io::Write as _;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, file)
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

impl Session {
    /// The state a save starts from: `None` with no image.
    pub fn save_check(&self) -> Option<SaveCheck> {
        let img = self.image()?;
        let member = img.ledger.as_ref().and_then(|l| l.members.iter().find(|m| m.sha256.as_deref() == Some(img.file_sha256.as_str())).map(|m| m.id.clone()));
        Some(SaveCheck {
            path: img.path.clone(),
            unsaved: self.unsaved(),
            member,
            checksum: self.image_checksum().ok().flatten(),
            fix: img.ledger.as_ref().and_then(|l| l.checksum.clone()),
        })
    }

    /// `save_image`: see [`Command::SaveImage`].
    pub(super) fn save_image(&mut self, path: String, fix: bool) -> Result<Value, SaveError> {
        if path.trim().is_empty() {
            return Err(SaveError::NoPath);
        }
        let check = self.save_check().ok_or(SaveError::NoImage)?;
        let mut fixed = None;
        if fix && check.sum_changed() {
            let word = check.fix.as_ref().ok_or(SaveError::NoFixWord)?;
            let want = check.checksum.as_ref().and_then(|c| c.sum_at_load).unwrap_or(0);
            let before = self.st().edits.len();
            self.fix_checksum(word.at).map_err(|e| SaveError::Fix(e.to_string()))?;
            let wrote = self.st().edits.len() > before;
            let now = self.image_checksum().ok().flatten().map(|c| c.sum);
            if now != Some(want) {
                if wrote {
                    let _ = self.undo_edits(Some(1));
                }
                return Err(SaveError::FixFailed { sum: now, want });
            }
            fixed = wrote.then_some(word.at);
        }
        let bytes = self.current_image().ok_or(SaveError::NoImage)?;
        let file = self.base.as_deref().map_or_else(|| PathBuf::from(&path), |b| b.join(&path));
        if let Err(e) = write_atomically(&file, &bytes) {
            if fixed.is_some() {
                let _ = self.undo_edits(Some(1));
            }
            return Err(SaveError::Write { path, error: e.to_string() });
        }
        let sha = crate::sha256::hex(&bytes);
        let touched = self.touched_now();
        self.rebase(path.clone(), &bytes, sha.clone(), touched);
        let c = self.image_checksum().ok().flatten();
        Ok(map([
            ("path", path.into()),
            ("size", bytes.len().into()),
            ("sha256", sha.into()),
            ("fixed_at", fixed.map(|a| a.to_string()).into()),
            ("checksum", c.as_ref().map(|c| c.rule.name()).into()),
            ("sum", c.as_ref().map(|c| hex(c.sum)).unwrap_or(Value::Null)),
            ("holds", c.as_ref().map(|c| c.holds()).into()),
            ("calibration", self.img().identity.calibration.to_string().into()),
        ]))
    }

    /// After a save: the file is `path`, and the bytes written are the baseline (§7.4). The
    /// machine, the edit record and the ledger are kept; the calibration id is the new bytes'.
    fn rebase(&mut self, path: String, bytes: &[u8], sha: String, touched: Vec<(ByteKey, u8)>) {
        let img = self.img();
        // The code is the image's as loaded (the editor never changes it), so the walk at load
        // still holds.
        let calibration = crate::machine_with_layout(bytes, img.layout.as_ref()).ok().map(|cpu| identity::identify_with(&cpu.bus, &img.code).calibration);
        let img = &mut self.loaded.as_mut().expect("checked").image;
        img.saved.extend(touched);
        img.saves += 1;
        img.name = path.rsplit(['/', '\\']).next().filter(|n| !n.is_empty()).unwrap_or(&path).to_string();
        img.path = path;
        img.file_sha256 = sha;
        if let Some(c) = calibration {
            img.identity.calibration = c;
        }
    }
}
