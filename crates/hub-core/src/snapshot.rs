use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::{HubError, Result};

/// The state of one file before an edit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub original: PathBuf,
    /// `None` if the file did not exist, so restoring removes it.
    pub copy: Option<PathBuf>,
}

impl Snapshot {
    /// Copies `file` to `<root>/.snapshots/<timestamp>/`.
    pub fn take(file: &Path, root: &Path) -> Result<Self> {
        let exists = file.try_exists().map_err(|e| HubError::io(file, e))?;
        if !exists {
            return Ok(Self {
                original: file.into(),
                copy: None,
            });
        }
        let name = file.file_name().ok_or_else(|| {
            HubError::io(file, std::io::Error::other("path has no file name"))
        })?;
        let base = root.join(".snapshots");
        std::fs::create_dir_all(&base).map_err(|e| HubError::io(&base, e))?;
        // No ':' in the name, which Windows forbids.
        let ts = Utc::now().format("%Y%m%dT%H%M%S%.6fZ").to_string();
        let mut dir = base.join(&ts);
        let mut n = 1;
        loop {
            match std::fs::create_dir(&dir) {
                Ok(()) => break,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    dir = base.join(format!("{ts}-{n}"));
                    n += 1;
                }
                Err(e) => return Err(HubError::io(&dir, e)),
            }
        }
        let copy = dir.join(name);
        std::fs::copy(file, &copy).map_err(|e| HubError::io(file, e))?;
        Ok(Self {
            original: file.into(),
            copy: Some(copy),
        })
    }

    pub fn restore(&self) -> Result<()> {
        let result = match &self.copy {
            Some(copy) => std::fs::copy(copy, &self.original).map(|_| ()),
            None => match std::fs::remove_file(&self.original) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                other => other,
            },
        };
        result.map_err(|e| HubError::io(&self.original, e))
    }
}
