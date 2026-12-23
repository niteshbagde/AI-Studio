use std::collections::HashMap;
use std::path::PathBuf;

use hub_core::HubConfig;
use serde::{Deserialize, Serialize};

use crate::{is_gguf, LlamaServerSidecar, ModelError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    HelperSummarizer,
    CodeDrafter,
    Critic,
    Embeddings,
}

/// Maps roles to models and keeps at most one model loaded.
#[derive(Debug)]
pub struct ModelBroker {
    config: HubConfig,
    roles: HashMap<Role, PathBuf>,
    active: Option<LlamaServerSidecar>,
}

impl ModelBroker {
    pub fn new(config: HubConfig) -> Self {
        Self {
            config,
            roles: HashMap::new(),
            active: None,
        }
    }

    pub fn assign(&mut self, role: Role, model: PathBuf) -> Result<(), ModelError> {
        if !is_gguf(&model) {
            return Err(ModelError::InvalidModel(model));
        }
        self.roles.insert(role, model);
        Ok(())
    }

    pub fn sidecar_for(&self, role: Role) -> Result<LlamaServerSidecar, ModelError> {
        let model = self.roles.get(&role).ok_or(ModelError::Unassigned(role))?;
        let c = &self.config;
        let mut sidecar = LlamaServerSidecar::new(
            c.llama_server_path.clone(),
            model.clone(),
            c.port,
            c.gpu_layers,
            c.context_size,
        );
        sidecar.embeddings = role == Role::Embeddings;
        Ok(sidecar)
    }

    /// Starts the role's model on demand, unloading a different one first.
    pub async fn load(&mut self, role: Role) -> Result<(), ModelError> {
        let mut next = self.sidecar_for(role)?;
        if let Some(active) = &mut self.active {
            if active.is_running() && active.args() == next.args() {
                return Ok(());
            }
        }
        self.unload().await?;
        next.start()?;
        self.active = Some(next);
        Ok(())
    }

    pub async fn unload(&mut self) -> Result<(), ModelError> {
        if let Some(active) = &mut self.active {
            active.stop().await?;
        }
        self.active = None;
        Ok(())
    }

    pub fn loaded_model(&mut self) -> Option<PathBuf> {
        let active = self.active.as_mut()?;
        active.is_running().then(|| active.model.clone())
    }
}
