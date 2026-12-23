//! Search types (stub, no provider yet) and safe config edits:
//! dry-run diff, snapshot, apply, verify, rollback.

use std::path::{Path, PathBuf};

use hub_core::{HubError, Snapshot};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ApplyError {
    #[error(transparent)]
    Hub(#[from] HubError),
    #[error("{0} changed since the dry run")]
    Stale(PathBuf),
    #[error("verification failed, change rolled back: {0}")]
    Verification(String),
}

/// A proposed edit. Creating one writes nothing.
#[derive(Debug, Clone)]
pub struct Plan {
    path: PathBuf,
    before: Option<String>,
    after: String,
    /// Unified diff; empty if nothing changes.
    pub diff: String,
}

fn read(path: &Path) -> Result<Option<String>, HubError> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(HubError::io(path, e)),
    }
}

pub fn dry_run(path: &Path, after: &str) -> Result<Plan, ApplyError> {
    let before = read(path)?;
    let name = path.display().to_string();
    let diff = similar::TextDiff::from_lines(before.as_deref().unwrap_or(""), after)
        .unified_diff()
        .header(&name, &name)
        .to_string();
    Ok(Plan {
        path: path.into(),
        before,
        after: after.into(),
        diff,
    })
}

impl Plan {
    /// Snapshots under `snapshot_root`, writes, then runs `verify` on the file.
    /// Returns the snapshot, which can undo the change later.
    pub fn apply(
        &self,
        snapshot_root: &Path,
        verify: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<Snapshot, ApplyError> {
        if read(&self.path)? != self.before {
            return Err(ApplyError::Stale(self.path.clone()));
        }
        let snapshot = Snapshot::take(&self.path, snapshot_root)?;
        if let Err(e) = std::fs::write(&self.path, &self.after) {
            // Best effort: the write error is the one to report.
            let _ = snapshot.restore();
            return Err(HubError::io(&self.path, e).into());
        }
        if let Err(reason) = verify(&self.path) {
            snapshot.restore()?;
            return Err(ApplyError::Verification(reason));
        }
        Ok(snapshot)
    }
}
