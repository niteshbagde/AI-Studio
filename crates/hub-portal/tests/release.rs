//! What a fresh install relies on: built-in pages, settings, the engine download, model search and
//! fetching results from a ComfyUI started elsewhere.

mod common;

use std::fs;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Path as UrlPath, RawQuery};
use axum::routing::get;
use axum::{Json, Router};
use common::*;
use serde_json::{json, Value};

#[tokio::test]
async fn pages_are_built_in_and_can_be_replaced() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = config(tmp.path());
    let root = cfg.root.clone();
    write(root.join("settings.json"), "{}");
    let c = start(cfg.clone()).await;
    for (path, mime) in [
        ("/", "text/html"),
        ("/settings.js", "text/javascript"),
        ("/uniform.css?v=5", "text/css"),
        ("/vendor/three/build/three.module.js", "text/javascript"),
        ("/workflows/presets.json", "application/json"),
    ] {
        let res = c.raw_get(path, None).await;
        assert_eq!(res.status(), 200, "{path}");
        assert_eq!(res.headers()["content-type"], mime, "{path}");
        assert!(!res.bytes().await.unwrap().is_empty(), "{path}");
    }
    for path in ["/nope.js", "/vendor", "/..%2FCargo.toml", "/%2e%2e/src-tauri/Cargo.toml"] {
        assert_eq!(c.raw_get(path, None).await.status(), 404, "{path}");
    }
    assert!(c.get("/api/studio/presets").await.as_array().unwrap().iter().all(|p| p["available"] == true));
    assert!(!c.get("/api/catalog").await.as_array().unwrap().is_empty());

    let ui = tmp.path().join("ui");
    write(ui.join("start.js"), "dev");
    cfg.overlay = Some(ui);
    let dev = start(cfg).await;
    assert_eq!(dev.raw_get("/start.js", None).await.text().await.unwrap(), "dev");
    assert_eq!(dev.raw_get("/code.js", None).await.status(), 200, "the rest stays built in");
}

#[tokio::test]
async fn settings_are_checked_before_they_are_saved() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = config(tmp.path());
    let file = cfg.settings_file();
    let c = start(cfg.clone()).await;
    let first = c.get("/api/settings").await;
    assert_eq!(first["first_run"], true);
    assert_eq!(first["values"]["llama_server_path"], "", "a missing program is not shown");

    let empty = tmp.path().join("empty");
    let photos = tmp.path().join("photos");
    fs::create_dir_all(&empty).unwrap();
    write(photos.join("holiday.jpg"), "x");
    write(tmp.path().join("other-program"), "x");
    let (_, r) = c
        .post(
            "/api/settings",
            json!({"comfy_dir": empty, "model_dirs": [empty, "relative"],
                "llama_server_path": tmp.path().join("other-program"), "lmstudio_path": "/no/such",
                "ace_url": "http://example.com:8001", "ace_dir": "no", "workspace": "relative",
                "outputs_dir": photos, "nonsense": "1"}),
        )
        .await;
    assert_eq!(r["ok"], false);
    let mut bad: Vec<_> = r["errors"].as_object().unwrap().keys().cloned().collect();
    bad.sort();
    assert_eq!(
        bad,
        ["ace_dir", "ace_url", "comfy_dir", "llama_server_path", "lmstudio_path", "model_dirs",
         "nonsense", "outputs_dir", "workspace"]
    );
    assert!(!file.exists(), "nothing is saved when any value is bad");
    assert!(photos.join("holiday.jpg").is_file());
    for outputs in [json!("/"), json!(tmp.path().join("a&b")), json!(5)] {
        let (_, r) = c.post("/api/settings", json!({"outputs_dir": outputs})).await;
        assert_eq!(r["ok"], false, "{outputs}");
    }

    let comfy = tmp.path().join("MyComfy");
    write(comfy.join("main.py"), "");
    write(comfy.join("models/unet/a.gguf"), "x");
    let server = tmp.path().join("bin").join(format!("llama-server{}", std::env::consts::EXE_SUFFIX));
    write(&server, "");
    let outputs = tmp.path().join("new outputs");
    let (_, r) = c
        .post(
            "/api/settings",
            json!({"comfy_dir": comfy, "llama_server_path": server, "outputs_dir": outputs,
                "model_dirs": [empty, ""], "ace_url": "http://localhost:9001/"}),
        )
        .await;
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!((&r["first_run"], &r["values"]["ace_url"]), (&json!(false), &json!("http://localhost:9001")));
    assert_eq!(r["values"]["model_dirs"], json!([empty]));
    assert!(outputs.is_dir());
    // In use at once.
    assert_eq!(c.get("/api/models").await["comfyui"][0]["gb"], 0.0);
    assert_eq!(c.get("/api/llm/status").await["binary_found"], true);

    // Clearing a value goes back to the automatic one.
    let (_, r) = c.post("/api/settings", json!({"comfy_dir": ""})).await;
    assert_eq!(r["values"]["comfy_dir"], json!(cfg.comfy_dir));
    let saved: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert!(saved.get("comfy_dir").is_none() && saved["outputs_dir"] == json!(outputs));

    write(&file, "{ broken");
    let (_, r) = c.post("/api/settings", json!({"comfy_dir": comfy})).await;
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "{ broken");
}

#[tokio::test]
async fn settings_are_private_and_unconfigured_apps_say_so() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = config(tmp.path());
    cfg.comfy_dir = Default::default();
    for app in &mut cfg.apps {
        app.cmd.clear();
    }
    let c = start(cfg).await;
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    for path in ["/api/settings", "/settings.json", "/api/engine/status"] {
        let res = http.get(format!("{}{path}", c.base)).header("Host", "evil.example").send().await.unwrap();
        assert_eq!(res.status(), 403, "{path}");
    }
    let res = http
        .post(format!("{}/api/engine/download", c.base))
        .header("Origin", "http://evil.example")
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 403);
    for (app, word) in [("comfyui", "ComfyUI"), ("lmstudio", "LM Studio")] {
        let (code, r) = c.post(&format!("/api/launch/{app}"), json!({})).await;
        assert_eq!(code, 500);
        assert!(r["error"].as_str().unwrap().contains(word), "{r}");
    }
    let (_, r) = c
        .post("/api/download", json!({"url": "https://x/a.gguf", "folder": "unet"}))
        .await;
    assert_eq!(r["error"], "Set the ComfyUI folder in Settings first.");
}

async fn finished_download(c: &Client) -> Value {
    for _ in 0..400 {
        let v = c.get("/api/engine/status").await;
        if v["state"] != "working" {
            return v;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the download never ended");
}

/// A zip holding a stand-in `llama-server` script.
#[cfg(unix)]
fn engine_zip(script: &str) -> Vec<u8> {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
    zip.start_file("build/llama-server", options).unwrap();
    zip.write_all(script.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}

/// One test, so no other thread is spawning while a script is written (ETXTBSY).
#[cfg(unix)]
#[tokio::test]
async fn engine_download_keeps_the_old_engine_unless_the_new_one_runs() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = config(tmp.path());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let body = Arc::new(Mutex::new(engine_zip("#!/bin/sh\nexit 0\n")));
    let (served, url) = (body.clone(), format!("{base}/e.zip"));
    let mock = Router::new()
        .route(
            "/latest",
            get(move || {
                let url = url.clone();
                async move {
                    Json(json!({"assets": [{"name": "llama-b1-bin-win-vulkan-x64.zip", "browser_download_url": url}]}))
                }
            }),
        )
        .route("/e.zip", get(move || {
            let served = served.clone();
            async move { served.lock().unwrap().clone() }
        }));
    tokio::spawn(async move { axum::serve(listener, mock).await.unwrap() });
    cfg.engine_api = format!("{base}/latest");
    let engines = cfg.root.join("engines");
    let c = start(cfg).await;

    assert_eq!(c.post("/api/engine/download", json!({})).await.1["ok"], true);
    let v = finished_download(&c).await;
    assert_eq!(v["state"], "done", "{v}");
    let server = engines.join("llama-cpp/build/llama-server");
    assert!(server.is_file());
    assert_eq!(c.get("/api/settings").await["values"]["llama_server_path"], json!(server));
    assert_eq!(fs::read_dir(&engines).unwrap().count(), 1, "no leftovers");

    for bad in [engine_zip("#!/bin/sh\nexit 3\n"), b"not a zip".to_vec()] {
        *body.lock().unwrap() = bad;
        c.post("/api/engine/download", json!({})).await;
        let v = finished_download(&c).await;
        assert_eq!(v["state"], "failed", "{v}");
        assert_eq!(fs::read_to_string(&server).unwrap(), "#!/bin/sh\nexit 0\n");
        assert_eq!(fs::read_dir(&engines).unwrap().count(), 1, "no leftovers");
    }
}

#[tokio::test]
async fn engine_download_reports_an_unreachable_server() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = config(tmp.path());
    cfg.engine_api = format!("http://127.0.0.1:{}/latest", closed_port());
    let c = start(cfg).await;
    c.post("/api/engine/download", json!({})).await;
    assert_eq!(finished_download(&c).await["state"], "failed");
}

#[tokio::test]
async fn hugging_face_search_and_files() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = config(tmp.path());
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let (searches, trees) = (seen.clone(), seen.clone());
    let mock = Router::new()
        .route(
            "/api/models",
            get(move |RawQuery(q): RawQuery| {
                searches.lock().unwrap().push(q.unwrap_or_default());
                async {
                    Json(json!([{"id": "owner/Model-GGUF", "downloads": 9, "likes": 2},
                        {"id": "../evil"}, {"id": "no-slash"}]))
                }
            }),
        )
        .route(
            "/api/models/{owner}/{name}/tree/main",
            get(move |UrlPath((_, name)): UrlPath<(String, String)>, RawQuery(q): RawQuery| {
                trees.lock().unwrap().push(q.unwrap_or_default());
                async move {
                    if name == "odd" {
                        return Json(json!({"error": "Repository not found"}));
                    }
                    Json(json!([
                        {"type": "directory", "path": "split"},
                        {"type": "file", "path": "split/a b.gguf", "size": 2_500_000_000u64},
                        {"type": "file", "path": "vae.safetensors", "size": 10},
                        {"type": "file", "path": "README.md", "size": 1},
                        {"type": "file", "path": "../up.gguf"},
                        {"type": "file", "path": "x\\..\\up.gguf"},
                        {"type": "file", "path": "C:/up.gguf"},
                    ]))
                }
            }),
        );
    cfg.hf_url = format!("http://127.0.0.1:{}", spawn(mock).await);
    let c = start(cfg.clone()).await;

    let r = c.get("/api/hf/search?q=qwen%20%26limit%3D999").await;
    assert_eq!(r["models"], json!([{"id": "owner/Model-GGUF", "downloads": 9, "likes": 2}]), "{r}");
    assert_eq!(seen.lock().unwrap()[0], "search=qwen+%26limit%3D999&filter=gguf&sort=downloads&limit=20");

    let r = c.get("/api/hf/files?repo=owner/Model-GGUF").await;
    assert_eq!(
        r["files"],
        json!([
            {"path": "split/a b.gguf", "gb": 2.5,
             "url": "https://huggingface.co/owner/Model-GGUF/resolve/main/split/a%20b.gguf"},
            {"path": "vae.safetensors", "gb": 0.0,
             "url": "https://huggingface.co/owner/Model-GGUF/resolve/main/vae.safetensors"},
        ])
    );
    assert_eq!(seen.lock().unwrap()[1], "recursive=true");

    for bad in ["", "?q=", "?q=%20"] {
        assert_eq!(c.get(&format!("/api/hf/search{bad}")).await["ok"], false);
    }
    let asked = seen.lock().unwrap().len();
    for repo in ["", "one", "a/b/c", "../x", "a/..", "a/b%3Fc", "a%5Cb/c", "https://evil/x"] {
        assert_eq!(c.get(&format!("/api/hf/files?repo={repo}")).await["ok"], false, "{repo}");
    }
    assert_eq!(seen.lock().unwrap().len(), asked, "bad names are not sent on");
    assert_eq!(c.get("/api/hf/files?repo=a/odd").await["ok"], false);

    cfg.hf_url = format!("http://127.0.0.1:{}", closed_port());
    let down = start(cfg).await;
    let r = down.get("/api/hf/search?q=x").await;
    assert!(r["error"].as_str().unwrap().starts_with("Hugging Face could not be reached"), "{r}");
}

#[tokio::test]
async fn results_of_an_outside_comfyui_are_copied_in() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = config(tmp.path());
    let mock = Router::new()
        .route(
            "/history/{id}",
            get(|| async {
                Json(json!({"p": {"status": {"status_str": "success"}, "outputs": {"9": {"images": [
                    {"filename": "a.png", "subfolder": "studio", "type": "output"},
                    {"filename": "tmp.png", "subfolder": "", "type": "temp"},
                    {"filename": "../escape.png", "subfolder": "", "type": "output"},
                    {"filename": "gone.png", "subfolder": "studio", "type": "output"},
                ]}}}}))
            }),
        )
        .route(
            "/view",
            get(|RawQuery(q): RawQuery| async move {
                if q.unwrap_or_default().contains("gone") {
                    Err(axum::http::StatusCode::NOT_FOUND)
                } else {
                    Ok("PICTURE")
                }
            }),
        );
    cfg.comfy_url = format!("http://127.0.0.1:{}", spawn(mock).await);
    let outputs = cfg.outputs();
    let c = start(cfg).await;
    assert_eq!(c.get("/api/studio/status/p").await["state"], "done");
    assert_eq!(fs::read_to_string(outputs.join("studio/a.png")).unwrap(), "PICTURE");
    for absent in ["studio/gone.png", "tmp.png", "../escape.png"] {
        assert!(!outputs.join(absent).exists(), "{absent}");
    }
}
