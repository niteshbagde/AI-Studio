mod obscura;
mod policy;

pub use obscura::{ObscuraAdapter, MAX_WAIT_SECS};
pub use policy::DomainPolicy;

use async_trait::async_trait;
use hub_core::CancellationToken;
use serde::Serialize;

/// Serializable so callers can show a fallback instead of crashing.
#[derive(Debug, thiserror::Error, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BrowserError {
    #[error("invalid URL: {reason}")]
    InvalidUrl { reason: String },
    #[error("blocked: {reason}")]
    Blocked { reason: String },
    #[error("browser binary '{binary}' not found. {hint}")]
    BinaryMissing { binary: String, hint: String },
    #[error("browser failed (exit {code:?}): {detail}")]
    Failed { code: Option<i32>, detail: String },
    #[error("browser timed out after {secs}s")]
    Timeout { secs: u64 },
    #[error("cancelled")]
    Cancelled,
}

#[async_trait]
pub trait BrowserEngine: Send + Sync {
    async fn fetch(&self, url: &str, cancel: &CancellationToken) -> Result<String, BrowserError>;
}
