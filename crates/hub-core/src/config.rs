use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{HubError, Result};

/// Stored as JSON. Missing fields take their defaults; unknown fields are rejected.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HubConfig {
    pub model_dirs: Vec<PathBuf>,
    pub llama_server_path: PathBuf,
    pub obscura_path: PathBuf,
    pub port: u16,
    pub gpu_layers: u32,
    pub context_size: u32,
    pub allow_domains: Vec<String>,
    pub deny_domains: Vec<String>,
}

impl Default for HubConfig {
    fn default() -> Self {
        Self {
            model_dirs: Vec::new(),
            llama_server_path: "llama-server".into(),
            obscura_path: "obscura".into(),
            port: 8080,
            gpu_layers: 0,
            context_size: 4096,
            allow_domains: Vec::new(),
            deny_domains: Vec::new(),
        }
    }
}

impl HubConfig {
    /// A missing file gives the defaults. An unreadable or invalid file is an error.
    pub fn load_or_default(path: &Path) -> Result<Self> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(HubError::io(path, e)),
        };
        // Windows editors may prepend a BOM.
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|source| {
            HubError::Json {
                path: path.into(),
                line: source.line(),
                source,
            }
        })
    }
}
