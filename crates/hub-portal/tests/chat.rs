//! Chat: streaming against a mock OpenAI server, the llama-server lifecycle and saved chats.

mod common;

use std::convert::Infallible;
#[cfg(unix)]
use std::fs;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use common::*;
use serde_json::{json, Value};
use tokio::sync::Notify;

const FIRST: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"one\"}}]}\n\n";
const REST: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"two\"}}]}\n\ndata: [DONE]\n\n";

/// Sends the first token, then waits for `gate` before the rest.
fn openai(gate: Arc<Notify>, seen: Arc<Mutex<Vec<Value>>>) -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route(
            "/v1/models",
            get(|| async { Json(json!({"data": [{"id": "text-embed"}, {"id": "qwen"}]})) }),
        )
        .route(
            "/v1/chat/completions",
            post(move |Json(body): Json<Value>| {
                let (gate, seen) = (gate.clone(), seen.clone());
                async move {
                    if body["messages"][0]["content"] == "too long" {
                        let error = json!({"error": {"message": "exceeds the context size"}});
                        return (StatusCode::BAD_REQUEST, Json(error)).into_response();
                    }
                    seen.lock().unwrap().push(body);
                    let parts = futures_util::stream::unfold(0, move |i| {
                        let gate = gate.clone();
                        async move {
                            if i == 1 {
                                gate.notified().await;
                            }
                            let part = [FIRST, REST].get(i)?;
                            Some((Ok::<_, Infallible>(Bytes::from_static(part.as_bytes())), i + 1))
                        }
                    });
                    Body::from_stream(parts).into_response()
                }
            }),
        )
}

/// Reads a whole stream, proving the first token arrives while the engine is still replying.
async fn read_gated(c: &Client, body: Value, gate: &Notify) -> String {
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let mut res = http
        .post(format!("{}/api/chat", c.base))
        .body(body.to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["content-type"], "text/event-stream");
    let first = tokio::time::timeout(Duration::from_secs(5), res.chunk())
        .await
        .expect("the first token was held back")
        .unwrap()
        .unwrap();
    assert_eq!(first, FIRST);
    gate.notify_one();
    let mut rest = Vec::new();
    while let Some(chunk) = res.chunk().await.unwrap() {
        rest.extend_from_slice(&chunk);
    }
    String::from_utf8(rest).unwrap()
}

#[tokio::test]
async fn streams_from_lm_studio_and_reports_failures() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = config(tmp.path());
    let ask = |content: Value| json!({"engine": "lmstudio", "messages": [{"role": "user", "content": content}]});

    let down = start(cfg.clone()).await;
    let (code, v) = down.post("/api/chat", ask(json!("hi"))).await;
    assert_eq!(code, 409, "{v}");

    let (gate, seen) = (Arc::new(Notify::new()), Arc::default());
    cfg.lms_url = format!("http://127.0.0.1:{}", spawn(openai(gate.clone(), Arc::clone(&seen))).await);
    let c = start(cfg).await;
    let picture = json!([{"type": "text", "text": "what is this"},
        {"type": "image_url", "image_url": {"url": "data:image/png;base64,AAAA"}}]);
    assert_eq!(read_gated(&c, ask(picture.clone()), &gate).await, REST);
    let sent: Value = seen.lock().unwrap()[0].clone();
    assert_eq!(sent["model"], "qwen", "embedding models are skipped");
    assert_eq!(sent["stream"], true);
    assert_eq!(sent["messages"][0]["content"], picture);

    let (code, v) = c.post("/api/chat", ask(json!("too long"))).await;
    assert_eq!(code, 502);
    assert!(v["error"].as_str().unwrap().contains("exceeds the context size"), "{v}");

    // The engine must never be told to fetch a URL.
    let remote = json!([{"type": "image_url", "image_url": {"url": "http://example.com/a.png"}}]);
    for body in [
        ask(remote),
        json!({"engine": "lmstudio", "messages": []}),
        json!({"engine": "lmstudio", "messages": [{"role": "tool", "content": "x"}]}),
        json!({"engine": "cloud", "messages": [{"role": "user", "content": "x"}]}),
    ] {
        assert_eq!(c.post("/api/chat", body).await.0, 400);
    }
    let (code, _) = c
        .post("/api/chat", json!({"engine": "llama", "messages": [{"role": "user", "content": "x"}]}))
        .await;
    assert_eq!(code, 409, "nothing is loaded");
}

/// One test, so no other thread is spawning while the script is written (ETXTBSY).
#[cfg(unix)]
#[tokio::test]
async fn llama_server_lifecycle() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = config(tmp.path());
    let models = cfg.model_dirs[0].clone();
    for name in [
        "vis/qwen-7b-Q4.gguf",
        "vis/mmproj-qwen-7b-f16.gguf",
        "plain/llama-00001-of-00002.gguf",
        "plain/llama-00002-of-00002.gguf",
    ] {
        write(models.join(name), "GGUF");
    }
    let args_file = tmp.path().join("args");
    let script = tmp.path().join("llama-server");
    let pid_file = tmp.path().join("pid");
    write(
        &script,
        format!(
            "#!/bin/sh\necho \"$@\" > '{}'\necho $$ > '{}'\nexec sleep 60\n",
            args_file.display(),
            pid_file.display()
        ),
    );
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    cfg.llama_server = script.clone();
    let port = cfg.llama_port;
    let missing = {
        let mut cfg = cfg.clone();
        cfg.llama_server = tmp.path().join("gone");
        cfg
    };
    let (router, handle) = hub_portal::build(cfg);
    let mut c = start(missing).await;
    let id = models.join("vis/qwen-7b-Q4.gguf");
    let (code, v) = c.post("/api/llm/start", json!({"model": id})).await;
    assert_eq!(code, 400, "{v}");
    c.base = format!("http://127.0.0.1:{}", spawn(router).await);

    let status = c.get("/api/llm/status").await;
    assert_eq!(status["engine"]["state"], "stopped");
    let names: Vec<_> = status["models"].as_array().unwrap().iter().map(|m| m["name"].clone()).collect();
    assert_eq!(names, ["llama-00001-of-00002", "qwen-7b-Q4"]);
    assert_eq!(status["models"][1]["vision"], true);
    assert_eq!(status["models"][0]["vision"], false);

    let (code, _) = c.post("/api/llm/start", json!({"model": script})).await;
    assert_eq!(code, 400, "only listed models can be loaded");
    let (code, _) = c.post("/api/llm/start", json!({"model": id, "ctx": -1})).await;
    assert_eq!(code, 400);
    let (code, v) = c.post("/api/llm/start", json!({"model": id, "ngl": 20, "ctx": "2048"})).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(c.get("/api/llm/status").await["engine"]["state"], "loading");
    let ask = json!({"engine": "llama", "messages": [{"role": "user", "content": "hi"}]});
    assert_eq!(c.post("/api/chat", ask.clone()).await.0, 409, "not before /health answers");

    // Now something answers on the sidecar's port.
    let gate = Arc::new(Notify::new());
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await.unwrap();
    let mock = openai(gate.clone(), Arc::default());
    let server = tokio::spawn(async move { axum::serve(listener, mock).await.unwrap() });
    let status = c.get("/api/llm/status").await;
    assert_eq!(status["engine"]["state"], "ready", "{status}");
    assert_eq!(read_gated(&c, ask, &gate).await, REST);
    let args = fs::read_to_string(&args_file).unwrap();
    let mmproj = models.join("vis/mmproj-qwen-7b-f16.gguf");
    assert_eq!(
        args.trim(),
        format!("-m {} --port {port} -ngl 20 -c 2048 --mmproj {}", id.display(), mmproj.display())
    );

    // The port is still taken after the old child is stopped: refuse, or /health would lie.
    let (code, v) = c.post("/api/llm/start", json!({"model": id})).await;
    assert_eq!(code, 409, "{v}");
    server.abort();
    let _ = server.await;

    let alive = || {
        let pid = fs::read_to_string(&pid_file).unwrap();
        fs::read_to_string(format!("/proc/{}/stat", pid.trim()))
            .is_ok_and(|s| !s.contains(") Z"))
    };
    let launch = || async {
        let _ = fs::remove_file(&pid_file);
        assert_eq!(c.post("/api/llm/start", json!({"model": id})).await.0, 200);
        while !fs::read_to_string(&pid_file).is_ok_and(|s| s.ends_with('\n')) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    launch().await;
    assert!(alive());
    assert_eq!(c.post("/api/llm/stop", json!({})).await.0, 200);
    assert!(!alive(), "stop waits for the process to go");
    assert_eq!(c.get("/api/llm/status").await["engine"]["state"], "stopped");

    // Loading a second model replaces the first: never two at once.
    launch().await;
    let first = fs::read_to_string(&pid_file).unwrap();
    launch().await;
    assert!(!std::path::Path::new(&format!("/proc/{}", first.trim())).exists());

    handle.shutdown();
    for _ in 0..200 {
        if !alive() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(!alive(), "app exit kills the server");
    assert_eq!(c.get("/api/llm/status").await["engine"]["state"], "failed");
    let (code, _) = c.post("/api/llm/start", json!({"model": id})).await;
    assert_eq!(code, 409, "nothing starts while closing");
}

#[tokio::test]
async fn chats_save_list_load_delete() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = config(tmp.path());
    let (outputs, root) = (cfg.outputs(), cfg.root.clone());
    let c = start(cfg).await;
    assert_eq!(c.get("/api/chats").await, json!([]));
    let messages = json!([{"role": "user", "content": "héllo"}]);
    let (code, v) = c.post("/api/chats/save", json!({"title": "First", "messages": messages})).await;
    assert_eq!(code, 200);
    let id = v["id"].as_str().unwrap().to_string();
    assert!(root.join(format!("Chats/{id}.json")).is_file());
    assert_eq!(c.get("/api/chats").await[0]["title"], "First");
    assert_eq!(c.get(&format!("/api/chats/{id}")).await["messages"], messages);
    assert_eq!(c.get("/api/gallery").await, json!([]), "chats are not gallery items");

    write(root.join("secret.json"), "{}");
    write(outputs.join("secret.json"), "{}");
    for bad in ["../secret", "..\\secret", "a/b", "C:x"] {
        let (code, _) = c.post("/api/chats/save", json!({"id": bad, "messages": []})).await;
        assert_eq!(code, 400, "{bad}");
        assert_eq!(c.post("/api/chats/delete", json!({"id": bad})).await.0, 404, "{bad}");
    }
    assert_eq!(c.raw_get("/api/chats/..%2Fsecret", None).await.status(), 404);
    assert_eq!(c.post("/api/chats/save", json!({"id": id})).await.0, 400);

    assert_eq!(c.post("/api/chats/delete", json!({"id": id})).await.0, 200);
    assert_eq!(c.get("/api/chats").await, json!([]));
    assert!(root.join(format!("Chats/_Trash/chat_{id}.json")).is_file(), "can be got back");
}

#[tokio::test]
async fn foreign_origins_and_hosts_are_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let c = start(config(tmp.path())).await;
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    for path in ["/api/chat", "/api/chats/save", "/api/llm/start", "/api/code/apply"] {
        let res = http
            .post(format!("{}{path}", c.base))
            .header("Origin", "http://evil.example")
            .body("{}")
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 403, "{path}");
    }
    for path in ["/api/chats", "/api/code/workspace", "/api/llm/status", "/media/out/Chats/x.json", "/Outputs/%43hats/x.json"] {
        let res = http
            .get(format!("{}{path}", c.base))
            .header("Host", format!("evil.example:{}", c.port))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 403, "{path}");
    }
}

#[tokio::test]
async fn overlay_files_come_before_the_portal_root() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = config(tmp.path());
    let ui = tmp.path().join("ui");
    write(cfg.root.join("index.html"), "old");
    write(cfg.root.join("gallery.js"), "root only");
    write(ui.join("index.html"), "new");
    write(tmp.path().join("secret.txt"), "secret");
    cfg.overlay = Some(ui);
    let c = start(cfg).await;
    for (path, want) in [("/", "new"), ("/index.html", "new"), ("/gallery.js", "root only")] {
        assert_eq!(c.raw_get(path, None).await.text().await.unwrap(), want, "{path}");
    }
    assert_eq!(c.raw_get("/..%2Fsecret.txt", None).await.status(), 404);
}

/// The files built into the program are the ones the default config serves.
#[tokio::test]
async fn shipped_overlay_has_the_new_tabs() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = config(tmp.path());
    cfg.overlay = hub_portal::PortalConfig::default().overlay;
    let c = start(cfg).await;
    let index = c.raw_get("/", None).await.text().await.unwrap();
    assert!(index.contains("chat.js") && index.contains("code.js"));
    for file in ["/chat.js", "/code.js", "/start.js"] {
        assert_eq!(c.raw_get(file, None).await.status(), 200, "{file}");
    }
}

#[test]
fn model_naming_rules_are_documented_here() {
    // Covered through /api/llm/status in the live Windows test (tests_live/chat_e2e.mjs);
    // this keeps the rules visible next to the other chat tests.
    let p = std::path::Path::new("C:/m/Jan-v3.5-4B-Q4_K_XL/model.gguf");
    assert_eq!(p.parent().unwrap().file_name().unwrap(), "Jan-v3.5-4B-Q4_K_XL");
}
