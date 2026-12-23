use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelInfo {
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
}

/// True if the file starts with the `GGUF` magic.
pub fn is_gguf(path: &Path) -> bool {
    let mut magic = [0u8; 4];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut magic))
        .is_ok()
        && &magic == b"GGUF"
}

/// Walks `dirs` for valid `*.gguf` files. Missing or unreadable entries are skipped.
pub fn discover(dirs: &[PathBuf]) -> Vec<ModelInfo> {
    let mut found: Vec<ModelInfo> = dirs
        .iter()
        .flat_map(|d| walkdir::WalkDir::new(d).into_iter().filter_map(Result::ok))
        .filter(|e| {
            e.path()
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("gguf"))
        })
        // `is_file` follows symlinks and keeps us from opening pipes.
        .filter(|e| e.path().is_file() && is_gguf(e.path()))
        .map(|e| ModelInfo {
            name: e
                .path()
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            size_bytes: std::fs::metadata(e.path()).map_or(0, |m| m.len()),
            path: e.into_path(),
        })
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found.dedup_by(|a, b| a.path == b.path);
    found
}
