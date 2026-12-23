//! In-process loading through `llama-cpp-2`. Only built with `--features embedded`.

use std::path::Path;

use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;

/// The backend must outlive the model, so both are kept together.
pub struct EmbeddedModel {
    pub model: LlamaModel,
    pub backend: LlamaBackend,
}

impl EmbeddedModel {
    /// llama.cpp allows one live backend, so only one of these can exist at a time.
    pub fn load(path: &Path, gpu_layers: u32) -> Result<Self, String> {
        let backend = LlamaBackend::init().map_err(|e| e.to_string())?;
        let params = LlamaModelParams::default().with_n_gpu_layers(gpu_layers);
        let model =
            LlamaModel::load_from_file(&backend, path, &params).map_err(|e| e.to_string())?;
        Ok(Self { model, backend })
    }
}
