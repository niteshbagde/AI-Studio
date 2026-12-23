pub mod broker;
pub mod discovery;
#[cfg(feature = "embedded")]
pub mod embedded;
pub mod sidecar;

pub use broker::{ModelBroker, Role};
pub use discovery::{discover, is_gguf, ModelInfo};
pub use sidecar::LlamaServerSidecar;

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("llama-server binary not found: {0}")]
    BinaryMissing(PathBuf),
    #[error("not a readable GGUF file: {0}")]
    InvalidModel(PathBuf),
    #[error("no model assigned to role {0:?}")]
    Unassigned(Role),
    #[error("sidecar is already running")]
    AlreadyRunning,
    #[error("sidecar process error: {0}")]
    Process(#[from] std::io::Error),
}
