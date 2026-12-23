use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use hub_core::CancellationToken;
use tokio::process::Command;
use url::{Host, Url};

use crate::policy::is_private;
use crate::{BrowserEngine, BrowserError, DomainPolicy};

pub const MAX_WAIT_SECS: u64 = 30;
/// Time allowed for startup and page load on top of `--wait`.
const GRACE_SECS: u64 = 30;

#[derive(Debug, Clone)]
pub struct ObscuraAdapter {
    pub binary: PathBuf,
    pub wait_secs: u64,
    pub policy: DomainPolicy,
}

impl ObscuraAdapter {
    pub fn new(binary: PathBuf, policy: DomainPolicy) -> Self {
        Self {
            binary,
            wait_secs: 5,
            policy,
        }
    }

    /// Arguments for `obscura fetch <url> --wait <n>`, after the policy check.
    pub fn fetch_args(&self, url: &str) -> Result<Vec<OsString>, BrowserError> {
        let url = self.policy.check(url)?;
        let wait = self.wait_secs.min(MAX_WAIT_SECS);
        Ok(vec![
            "fetch".into(),
            url.as_str().into(),
            "--wait".into(),
            wait.to_string().into(),
        ])
    }

    /// Refuses public-looking names that resolve to private addresses.
    async fn check_resolved(&self, url: &Url) -> Result<(), BrowserError> {
        let Some(Host::Domain(domain)) = url.host() else {
            return Ok(());
        };
        if self.policy.allow_private {
            return Ok(());
        }
        let port = url.port_or_known_default().unwrap_or(80);
        let mut addrs = tokio::net::lookup_host((domain, port))
            .await
            .map_err(|e| BrowserError::Blocked {
                reason: format!("cannot resolve '{domain}': {e}"),
            })?;
        if addrs.any(|a| is_private(a.ip())) {
            return Err(BrowserError::Blocked {
                reason: format!("'{domain}' resolves to a private address"),
            });
        }
        Ok(())
    }

    async fn run(&self, url: &str) -> Result<String, BrowserError> {
        let args = self.fetch_args(url)?;
        self.check_resolved(&self.policy.check(url)?).await?;
        let secs = self.wait_secs.min(MAX_WAIT_SECS) + GRACE_SECS;
        let child = Command::new(&self.binary)
            .args(args)
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .output();
        let output = tokio::time::timeout(Duration::from_secs(secs), child)
            .await
            .map_err(|_| BrowserError::Timeout { secs })?
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => BrowserError::BinaryMissing {
                    binary: self.binary.display().to_string(),
                    hint: "Install obscura or set obscura_path in the config.".into(),
                },
                _ => BrowserError::Failed {
                    code: None,
                    detail: e.to_string(),
                },
            })?;
        if !output.status.success() {
            return Err(BrowserError::Failed {
                code: output.status.code(),
                detail: String::from_utf8_lossy(&output.stderr).trim().into(),
            });
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

#[async_trait]
impl BrowserEngine for ObscuraAdapter {
    async fn fetch(&self, url: &str, cancel: &CancellationToken) -> Result<String, BrowserError> {
        // Dropping `run` kills the child.
        tokio::select! {
            biased;
            _ = cancel.cancelled() => Err(BrowserError::Cancelled),
            result = self.run(url) => result,
        }
    }
}
