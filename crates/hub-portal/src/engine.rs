//! "Download engine": the latest llama.cpp Windows Vulkan build, checked before it replaces the
//! one in use.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};

use crate::config::exe;
use crate::util::{self, text};
use crate::{chat, lock, settings, Portal, Shared};

pub(crate) fn status(app: &Portal) -> Value {
    lock(&app.engine_download).clone()
}

fn set(app: &Portal, state: &str, msg: impl Into<String>) {
    *lock(&app.engine_download) = json!({"state": state, "msg": msg.into()});
}

/// (name, url) of the Windows Vulkan x64 zip in a GitHub release.
fn pick_asset(release: &Value) -> Result<(String, String), String> {
    release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| (text(&a["name"]), text(&a["browser_download_url"])))
        .find(|(name, url)| {
            name.contains("win-vulkan-x64") && name.ends_with(".zip") && !url.is_empty()
        })
        .map(|(name, url)| (name.to_string(), url.to_string()))
        .ok_or_else(|| "the latest llama.cpp release has no Windows Vulkan x64 zip".into())
}

pub(crate) fn start(app: &Shared) -> Value {
    {
        let mut state = lock(&app.engine_download);
        if state["state"] == "working" {
            return json!({"ok": true, "note": "already downloading"});
        }
        *state = json!({"state": "working", "msg": "Looking for the latest version..."});
    }
    let app = app.clone();
    tokio::spawn(async move {
        match install(&app).await {
            Ok(msg) => set(&app, "done", msg),
            Err(e) => set(&app, "failed", e),
        }
    });
    json!({"ok": true, "note": "started"})
}

async fn install(app: &Shared) -> Result<String, String> {
    let cfg = app.cfg();
    let release = util::curl_json(&cfg.engine_api).await?;
    let (name, url) = pick_asset(&release)?;
    // Only the mock server used in tests may be plain http.
    if !(url.starts_with("https://")
        || cfg.engine_api.starts_with("http://127.0.0.1:") && url.starts_with("http://127.0.0.1:"))
    {
        return Err("the download address is not https".into());
    }
    let engines = cfg.root.join("engines");
    fs::create_dir_all(&engines).map_err(|e| e.to_string())?;
    let zip = engines.join("llama-cpp.zip.part");
    let fresh = engines.join("llama-cpp.new");
    let result = async {
        set(app, "working", format!("Downloading {name}..."));
        util::curl_to(&url, &zip).await?;
        set(app, "working", "Unpacking...");
        let _ = fs::remove_dir_all(&fresh);
        unzip(zip.clone(), fresh.clone()).await?;
        let found = find(&fresh).ok_or("the zip has no llama-server in it")?;
        set(app, "working", "Checking the engine...");
        verify(&found).await?;
        let inside = found
            .strip_prefix(&fresh)
            .map_err(|e| e.to_string())?
            .to_path_buf();
        let dir = engines.join("llama-cpp");
        // A running server locks its files on Windows.
        let _op = app.llm.op.lock().await;
        chat::unload(app).await?;
        if dir.exists() {
            fs::remove_dir_all(&dir).map_err(|e| format!("cannot replace the old engine: {e}"))?;
        }
        fs::rename(&fresh, &dir).map_err(|e| e.to_string())?;
        let path = json!(dir.join(inside));
        settings::write(&cfg, &[("llama_server_path".into(), Some(path))])?;
        Ok(format!("The chat engine is ready ({name})."))
    }
    .await;
    let _ = fs::remove_file(&zip);
    let _ = fs::remove_dir_all(&fresh);
    result
}

async fn unzip(zip: PathBuf, to: PathBuf) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let file = fs::File::open(zip).map_err(|e| e.to_string())?;
        // `extract` refuses entries that would land outside the folder.
        zip::ZipArchive::new(file)
            .and_then(|mut z| z.extract(to))
            .map_err(|e| format!("cannot unpack the download: {e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn find(dir: &Path) -> Option<PathBuf> {
    walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .find(|e| e.file_type().is_file() && *e.file_name() == *exe("llama-server"))
        .map(|e| e.into_path())
}

async fn verify(server: &Path) -> Result<(), String> {
    let mut cmd = util::hidden(server);
    cmd.arg("--version").kill_on_drop(true);
    match tokio::time::timeout(Duration::from_secs(60), cmd.output()).await {
        Ok(Ok(out)) if out.status.success() => Ok(()),
        Ok(Ok(out)) => Err(format!("the engine did not run ({})", out.status)),
        Ok(Err(e)) => Err(format!("the engine did not run: {e}")),
        Err(_) => Err("the engine did not answer".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_windows_vulkan_x64_zip() {
        let asset = |name: &str| json!({"name": name, "browser_download_url": format!("https://x/{name}")});
        let release = json!({"assets": [
            asset("llama-b1-bin-ubuntu-vulkan-x64.zip"),
            asset("llama-b1-bin-win-cpu-x64.zip"),
            asset("llama-b1-bin-win-vulkan-arm64.zip"),
            asset("llama-b1-bin-win-vulkan-x64.zip.sha256"),
            asset("llama-b1-bin-win-vulkan-x64.zip"),
        ]});
        assert_eq!(pick_asset(&release).unwrap().0, "llama-b1-bin-win-vulkan-x64.zip");
        for bad in [
            json!({}),
            json!({"message": "API rate limit exceeded"}),
            json!({"assets": [asset("llama-b1-bin-win-cpu-x64.zip")]}),
            json!({"assets": [{"name": "llama-b1-bin-win-vulkan-x64.zip"}]}),
        ] {
            assert!(pick_asset(&bad).is_err(), "{bad}");
        }
    }
}
