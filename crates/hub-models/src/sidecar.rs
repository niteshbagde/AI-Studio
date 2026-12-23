use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Stdio;

use tokio::process::{Child, Command};

use crate::{is_gguf, ModelError};

/// A managed `llama-server` child process. Dropping it kills the process.
#[derive(Debug)]
pub struct LlamaServerSidecar {
    pub binary: PathBuf,
    pub model: PathBuf,
    pub port: u16,
    pub gpu_layers: u32,
    pub context_size: u32,
    pub embeddings: bool,
    /// Appended after the standard flags.
    pub extra_args: Vec<OsString>,
    child: Option<Child>,
}

impl LlamaServerSidecar {
    pub fn new(binary: PathBuf, model: PathBuf, port: u16, gpu_layers: u32, context_size: u32) -> Self {
        Self {
            binary,
            model,
            port,
            gpu_layers,
            context_size,
            embeddings: false,
            extra_args: Vec::new(),
            child: None,
        }
    }

    pub fn args(&self) -> Vec<OsString> {
        let mut args: Vec<OsString> = vec!["-m".into(), self.model.clone().into()];
        for (flag, value) in [
            ("--port", self.port.to_string()),
            ("-ngl", self.gpu_layers.to_string()),
            ("-c", self.context_size.to_string()),
        ] {
            args.push(flag.into());
            args.push(value.into());
        }
        if self.embeddings {
            args.push("--embeddings".into());
        }
        args.extend(self.extra_args.iter().cloned());
        args
    }

    /// Spawns the server. It does not wait for the model to finish loading.
    pub fn start(&mut self) -> Result<(), ModelError> {
        if self.is_running() {
            return Err(ModelError::AlreadyRunning);
        }
        if !is_gguf(&self.model) {
            return Err(ModelError::InvalidModel(self.model.clone()));
        }
        let mut command = Command::new(&self.binary);
        // No console window when started from the GUI app.
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let child = command
            .args(self.args())
            .stdin(Stdio::null())
            // Not piped: an unread pipe would eventually block the server.
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => ModelError::BinaryMissing(self.binary.clone()),
                _ => ModelError::Process(e),
            })?;
        self.child = Some(child);
        Ok(())
    }

    pub fn is_running(&mut self) -> bool {
        match &mut self.child {
            Some(child) => matches!(child.try_wait(), Ok(None)),
            None => false,
        }
    }

    /// Kills without waiting, for app exit where nothing can be awaited.
    pub fn kill_now(&mut self) {
        if let Some(child) = &mut self.child {
            // Fails only if it has already exited.
            let _ = child.start_kill();
        }
    }

    /// Stops the server. Safe to call when it is not running.
    pub async fn stop(&mut self) -> Result<(), ModelError> {
        if self.is_running() {
            if let Some(child) = &mut self.child {
                child.kill().await?;
            }
        }
        self.child = None;
        Ok(())
    }
}
