use std::ffi::OsString;
use std::path::{Path, PathBuf};

use hub_core::HubConfig;
use hub_models::{discover, LlamaServerSidecar, ModelBroker, ModelError, Role};

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("hub-models-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn model(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, b"GGUF\x03\0\0\0").unwrap();
    path
}

#[test]
fn discovery_validates_extension_and_magic() {
    let dir = tmp("discover");
    std::fs::create_dir(dir.join("sub")).unwrap();
    std::fs::create_dir(dir.join("folder.gguf")).unwrap();
    let a = model(&dir, "a.gguf");
    let b = model(&dir.join("sub"), "b.GGUF");
    model(&dir, "not-a-model.bin");
    std::fs::write(dir.join("bad.gguf"), b"NOPE....").unwrap();
    std::fs::write(dir.join("short.gguf"), b"GG").unwrap();

    let found = discover(&[dir.clone(), dir.join("missing"), dir.clone()]);
    let paths: Vec<_> = found.iter().map(|m| m.path.clone()).collect();
    assert_eq!(paths, [a, b]);
    assert_eq!(found[0].name, "a");
    assert_eq!(found[0].size_bytes, 8);
}

#[test]
fn command_line_has_model_port_layers_context() {
    let s = LlamaServerSidecar::new("llama-server".into(), "m dir/a.gguf".into(), 8123, 20, 2048);
    let expected = ["-m", "m dir/a.gguf", "--port", "8123", "-ngl", "20", "-c", "2048"];
    assert_eq!(s.args(), expected.map(OsString::from));
}

#[tokio::test]
async fn start_fails_cleanly_without_binary_or_model() {
    let dir = tmp("nobin");
    let mut s = LlamaServerSidecar::new(dir.join("no-such-server"), model(&dir, "a.gguf"), 1, 0, 1);
    assert!(matches!(s.start(), Err(ModelError::BinaryMissing(_))));
    assert!(!s.is_running());
    s.stop().await.unwrap();

    s.model = dir.join("missing.gguf");
    assert!(matches!(s.start(), Err(ModelError::InvalidModel(_))));
}

#[tokio::test]
async fn broker_requires_assignment_and_valid_model() {
    let dir = tmp("broker");
    let config = HubConfig {
        llama_server_path: dir.join("no-such-server"),
        ..HubConfig::default()
    };
    let mut broker = ModelBroker::new(config);
    assert!(matches!(
        broker.load(Role::Critic).await,
        Err(ModelError::Unassigned(Role::Critic))
    ));
    assert!(matches!(
        broker.assign(Role::Critic, dir.join("missing.gguf")),
        Err(ModelError::InvalidModel(_))
    ));
    broker.assign(Role::Embeddings, model(&dir, "e.gguf")).unwrap();
    let args = broker.sidecar_for(Role::Embeddings).unwrap().args();
    assert_eq!(args.last().unwrap(), "--embeddings");
    assert!(matches!(
        broker.load(Role::Embeddings).await,
        Err(ModelError::BinaryMissing(_))
    ));
    assert_eq!(broker.loaded_model(), None);
    broker.unload().await.unwrap();
}

/// Uses a shell script as a stand-in server, so Unix only.
#[cfg(unix)]
#[tokio::test]
async fn broker_starts_swaps_and_unloads() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tmp("lifecycle");
    let server = dir.join("fake-server");
    std::fs::write(&server, "#!/bin/sh\nexec sleep 30\n").unwrap();
    std::fs::set_permissions(&server, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut broker = ModelBroker::new(HubConfig {
        llama_server_path: server,
        ..HubConfig::default()
    });
    let a = model(&dir, "a.gguf");
    let b = model(&dir, "b.gguf");
    broker.assign(Role::CodeDrafter, a.clone()).unwrap();
    broker.assign(Role::Critic, b.clone()).unwrap();

    broker.load(Role::CodeDrafter).await.unwrap();
    broker.load(Role::CodeDrafter).await.unwrap();
    assert_eq!(broker.loaded_model(), Some(a));
    broker.load(Role::Critic).await.unwrap();
    assert_eq!(broker.loaded_model(), Some(b));
    broker.unload().await.unwrap();
    assert_eq!(broker.loaded_model(), None);
}
