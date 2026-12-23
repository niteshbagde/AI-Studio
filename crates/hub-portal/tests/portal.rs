//! Behaviour and failure cases, with mock ComfyUI and ACE-Step servers.

mod common;

use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::Path as UrlPath;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use common::*;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const WORKFLOW: &str = r#"{
 "4": {"class_type": "CLIPTextEncode", "inputs": {"text": "old positive"}},
 "5": {"class_type": "CLIPTextEncode", "inputs": {"text": "old negative"}},
 "6": {"class_type": "EmptyLatentImage", "inputs": {"width": 768, "height": 768}},
 "7": {"class_type": "LTXVConditioning", "inputs": {"positive": ["4", 0], "negative": ["5", 0]}},
 "9": {"class_type": "KSampler", "inputs": {"seed": 0, "steps": 8, "positive": ["7", 0], "negative": ["7", 1]}},
 "13": {"class_type": "SaveImage", "inputs": {}}
}"#;

#[tokio::test]
async fn studio_generate_then_status() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = config(tmp.path());
    let root = cfg.root.clone();
    write(
        root.join("workflows/presets.json"),
        r#"[{"id":"t2i","title":"Picture","file":"w.json"},
        {"id":"i2v","title":"Animate","file":"w.json","needs_image":true}]"#,
    );
    write(root.join("workflows/w.json"), WORKFLOW);

    let sent = Arc::new(Mutex::new(Vec::<Value>::new()));
    let polls = Arc::new(AtomicUsize::new(0));
    let out = cfg.outputs();
    let (seen, count) = (sent.clone(), polls.clone());
    let mock = Router::new()
        .route("/prompt", post(move |Json(body): Json<Value>| {
            let seen = seen.clone();
            async move {
                if body["prompt"]["4"]["inputs"]["text"] == "boom" {
                    let error = json!({"error": {"message": "invalid"}, "node_errors": {"9": {"class_type": "KSampler",
                        "errors": [{"message": "Value not in list", "extra_info": {"input_name": "sampler_name"}}]}}});
                    return (StatusCode::BAD_REQUEST, Json(error));
                }
                seen.lock().unwrap().push(body);
                (StatusCode::OK, Json(json!({"prompt_id": "p1"})))
            }
        }))
        .route("/history/{id}", get(move |UrlPath(id): UrlPath<String>| {
            let (count, out) = (count.clone(), out.clone());
            async move {
                if id == "bad" {
                    return Json(json!({"bad": {"status": {"status_str": "error",
                        "messages": [["execution_error", {"exception_message": "out of memory"}]]}, "outputs": {}}}));
                }
                if count.fetch_add(1, Ordering::SeqCst) < 2 {
                    return Json(json!({}));
                }
                write(out.join("Images/2026-12-23/first one_00001_.png"), "1");
                write(out.join("loose_00001_.png"), "2");
                // Node "13" comes first: the UI takes files[0], so ComfyUI's order must survive.
                Json(json!({"p1": {"status": {"status_str": "success"}, "outputs": {
                    "13": {"images": [{"filename": "first one_00001_.png", "subfolder": "Images\\2026-12-23"}], "animated": [true]},
                    "9": {"images": [{"filename": "loose_00001_.png", "subfolder": ""}]}}}}))
            }
        }))
        .route("/queue", get({
            let polls = polls.clone();
            move || {
                let running = polls.load(Ordering::SeqCst) > 1;
                async move { Json(json!({"queue_running": if running { json!([[0, "p1"]]) } else { json!([]) }})) }
            }
        }))
        .route("/upload/image", post(|body: Bytes| async move {
            let text = String::from_utf8_lossy(&body).into_owned();
            assert!(text.contains("name=\"image\"") && text.contains("hello"));
            let name = text.split("filename=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
            Json(json!({"name": name}))
        }));
    cfg.comfy_url = format!("http://127.0.0.1:{}", spawn(mock).await);
    let c = start(cfg).await;

    let (_, r) = c
        .post(
            "/api/studio/generate",
            json!({"preset": "t2i", "prompt": " a fox ", "negative": "blur",
        "width": "512", "steps": 4, "seed": "7"}),
        )
        .await;
    assert_eq!(r, json!({"ok": true, "id": "p1", "seed": 7}));
    let wf = sent.lock().unwrap()[0]["prompt"].clone();
    assert_eq!(wf["4"]["inputs"]["text"], "a fox");
    assert_eq!(wf["5"]["inputs"]["text"], "blur");
    assert_eq!(wf["6"]["inputs"], json!({"width": 512, "height": 768}));
    assert_eq!(
        (&wf["9"]["inputs"]["seed"], &wf["9"]["inputs"]["steps"]),
        (&json!(7), &json!(4))
    );

    assert_eq!(
        c.get("/api/studio/status/p1").await,
        json!({"state": "queued"})
    );
    assert_eq!(
        c.get("/api/studio/status/p1").await,
        json!({"state": "running"})
    );
    let done = c.get("/api/studio/status/p1").await;
    assert_eq!(done["state"], "done", "{done}");
    let files = done["files"].as_array().unwrap();
    assert_eq!(
        files[0],
        "/media/out/Images/2026-12-23/first%20one_00001_.png"
    );
    assert!(
        files[1].as_str().unwrap().starts_with("/media/out/Images/"),
        "loose file is tidied: {done}"
    );
    assert_eq!(
        c.raw_get(files[0].as_str().unwrap(), None).await.status(),
        200
    );
    let meta: Value =
        serde_json::from_str(&fs::read_to_string(root.join("gallery_meta.json")).unwrap()).unwrap();
    assert_eq!(
        meta["Images/2026-12-23/first one_00001_.png"]["prompt"],
        "a fox"
    );
    assert_eq!(meta["Images/2026-12-23/first one_00001_.png"]["seed"], 7);

    let (_, u) = c
        .post(
            "/api/studio/upload",
            json!({"name": "Me.PNG", "data": "aGVsbG8="}),
        )
        .await;
    let name = u["name"].as_str().unwrap();
    assert!(
        u["ok"] == true
            && name.starts_with("studio_")
            && name.ends_with(".png")
            && name.len() == 19,
        "{u}"
    );

    // Failures.
    assert_eq!(
        c.get("/api/studio/status/bad").await,
        json!({"state": "error", "msg": "out of memory"})
    );
    let (_, r) = c
        .post(
            "/api/studio/generate",
            json!({"preset": "t2i", "prompt": "boom"}),
        )
        .await;
    assert_eq!(
        r,
        json!({"ok": false, "error": "KSampler: Value not in list sampler_name"})
    );
    let (_, r) = c
        .post("/api/studio/generate", json!({"preset": "i2v"}))
        .await;
    assert_eq!(
        r,
        json!({"ok": false, "error": "This preset needs an input image."})
    );
    let (_, r) = c
        .post("/api/studio/generate", json!({"preset": "nope"}))
        .await;
    assert_eq!(
        r["error"],
        "ComfyUI not reachable or bad request: unknown preset"
    );
    assert_eq!(c.post("/api/studio/upload", json!({})).await.1["ok"], false);
}

#[tokio::test]
async fn studio_without_comfyui() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = config(tmp.path());
    write(
        cfg.root.join("workflows/presets.json"),
        r#"[{"id":"t2i","title":"P","file":"w.json"}]"#,
    );
    write(cfg.root.join("workflows/w.json"), "{}");
    let c = start(cfg).await;
    let (code, r) = c
        .post("/api/studio/generate", json!({"preset": "t2i"}))
        .await;
    assert_eq!((code, &r["ok"]), (200, &json!(false)));
    assert!(r["error"]
        .as_str()
        .unwrap()
        .starts_with("ComfyUI not reachable"));
    assert_eq!(c.get("/api/studio/status/x").await["state"], "error");
}

/// Sends the request line untouched; HTTP clients would normalise "..".
async fn raw(port: u16, path: &str) -> (u16, String) {
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).await.unwrap();
    let text = String::from_utf8_lossy(&out).into_owned();
    (text.split(' ').nth(1).unwrap().parse().unwrap(), text)
}

#[tokio::test]
async fn path_traversal_is_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = config(tmp.path());
    let root = cfg.root.clone();
    write(tmp.path().join("secret.wav"), "TOPSECRET");
    write(root.join("secret.wav"), "TOPSECRET");
    write(root.join("Outputs/Images/ok.png"), "ok");
    write(root.join("music_refs/ok.wav"), "ok");
    let absolute = tmp
        .path()
        .join("secret.wav")
        .to_string_lossy()
        .replace('/', "%2F");
    let c = start(cfg).await;

    assert_eq!(raw(c.port, "/media/out/Images/ok.png").await.0, 200);
    assert_eq!(raw(c.port, "/api/music/ref/ok.wav").await.0, 200);
    for path in [
        "/media/out/../secret.wav",
        "/media/out/%2e%2e/secret.wav",
        "/media/out/%2E%2E%2Fsecret.wav",
        "/media/out/..%5Csecret.wav",
        "/media/out/Images/../../secret.wav",
        "/media/out/..%20/secret.wav",
        "/media/out/C:%5Csecret.wav",
        &format!("/media/out/{absolute}"),
        "/media/secret.wav",
        "/api/music/ref/../secret.wav",
        "/api/music/ref/..%2Fsecret.wav",
        "/api/music/ref/%2e%2e%5csecret.wav",
        &format!("/api/music/ref/{absolute}"),
        "/api/music/ref/..",
        "/../secret.wav",
        "/%2e%2e/secret.wav",
        "/..%2fsecret.wav",
    ] {
        let (code, body) = raw(c.port, path).await;
        assert_eq!(code, 404, "{path}");
        assert!(!body.contains("TOPSECRET"), "{path}");
    }

    let (_, r) = c
        .post(
            "/api/gallery/delete",
            json!({"rels": ["../secret.wav", "../../secret.wav"]}),
        )
        .await;
    assert_eq!(r, json!({"ok": true, "deleted": 0}));
    assert_eq!(
        c.post(
            "/api/gallery/fav",
            json!({"rel": "../secret.wav", "on": true})
        )
        .await
        .1,
        json!({"ok": false})
    );
    assert!(root.join("secret.wav").exists() && tmp.path().join("secret.wav").exists());
    for url in [
        "https://x/..%2F..%2Fevil",
        "https://huggingface.co/../../resolve/a.gguf",
        "http://x/a.gguf",
    ] {
        let (_, r) = c
            .post("/api/download", json!({"url": url, "folder": "lmstudio"}))
            .await;
        assert_eq!(r["ok"], false, "{url}");
    }
}

#[tokio::test]
async fn media_ranges_and_static_files() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = config(tmp.path());
    write(cfg.outputs().join("Videos/v.mp4"), "0123456789");
    write(cfg.root.join("index.html"), "<html>studio</html>");
    write(cfg.root.join("studio.js"), "1");
    let c = start(cfg).await;

    for (range, code, body, content_range) in [
        (None, 200, "0123456789", None),
        (Some("bytes=2-4"), 206, "234", Some("bytes 2-4/10")),
        (Some("bytes=7-"), 206, "789", Some("bytes 7-9/10")),
        (Some("bytes=-3"), 206, "789", Some("bytes 7-9/10")),
        (Some("bytes=5-99"), 206, "56789", Some("bytes 5-9/10")),
        (Some("bytes=abc"), 200, "0123456789", None),
        (Some("bytes=10-"), 416, "", Some("bytes */10")),
        (Some("bytes=5-2"), 416, "", Some("bytes */10")),
    ] {
        let res = c.raw_get("/media/out/Videos/v.mp4", range).await;
        assert_eq!(res.status(), code, "{range:?}");
        let got = res
            .headers()
            .get("content-range")
            .map(|v| v.to_str().unwrap().to_string());
        assert_eq!(got.as_deref(), content_range, "{range:?}");
        if code != 416 {
            assert_eq!(res.headers()["content-type"], "video/mp4");
            assert_eq!(
                res.headers()["content-length"],
                body.len().to_string().as_str()
            );
        }
        assert_eq!(res.text().await.unwrap(), body);
    }
    let page = c.raw_get("/", None).await;
    assert_eq!(page.headers()["content-type"], "text/html");
    assert_eq!(page.text().await.unwrap(), "<html>studio</html>");
    assert_eq!(
        c.raw_get("/studio.js?v=5", None).await.headers()["content-type"],
        "text/javascript"
    );
    assert_eq!(c.raw_get("/nope.js", None).await.status(), 404);
    assert_eq!(c.raw_get("/api/nope", None).await.status(), 404);
    assert_eq!(
        c.post("/api/nope", json!({})).await,
        (404, json!({"ok": false}))
    );
}

#[tokio::test]
async fn gallery_state_and_launch_failures() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = config(tmp.path());
    let root = cfg.root.clone();
    write(root.join("Outputs/Images/2026-01-01/a.png"), "a");
    let c = start(cfg).await;
    let rel = "Images/2026-01-01/a.png";
    let meta = || {
        serde_json::from_str::<Value>(&fs::read_to_string(root.join("gallery_meta.json")).unwrap())
            .unwrap()
    };

    assert_eq!(
        c.post("/api/gallery/fav", json!({"rel": rel, "on": true}))
            .await
            .1,
        json!({"ok": true})
    );
    assert_eq!(meta()[rel]["fav"], true);
    assert_eq!(
        c.post("/api/gallery/delete", json!({"rels": [rel, "missing.png"]}))
            .await
            .1,
        json!({"ok": true, "deleted": 1})
    );
    assert_eq!(meta(), json!({}));
    assert_eq!(c.get("/api/gallery").await, json!([]));
    assert!(fs::read_dir(root.join("Outputs/_Trash")).unwrap().count() == 1);
    assert!(fs::read_dir(&root).unwrap().all(|e| !e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .ends_with(".tmp")));

    // A state file that cannot be parsed is left alone rather than replaced.
    write(root.join("Outputs/b.png"), "b");
    write(root.join("gallery_meta.json"), "{half");
    let items = c.get("/api/gallery").await;
    assert_eq!(
        c.post(
            "/api/gallery/fav",
            json!({"rel": items[0]["rel"], "on": true})
        )
        .await
        .1,
        json!({"ok": false})
    );
    assert_eq!(
        fs::read_to_string(root.join("gallery_meta.json")).unwrap(),
        "{half"
    );

    assert_eq!(
        c.post("/api/launch/nope", json!({})).await,
        (404, json!({"ok": false, "error": "unknown app"}))
    );
    let (code, r) = c.post("/api/launch/lmstudio", json!({})).await;
    assert_eq!((code, &r["ok"]), (500, &json!(false)));
    assert_eq!(c.post("/api/openfolder/nope", json!({})).await.0, 404);
    assert_eq!(
        c.post(
            "/api/download",
            json!({"url": "https://x/a.gguf", "folder": "nope"})
        )
        .await
        .1["ok"],
        false
    );
}

#[tokio::test]
async fn failed_download_is_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = config(tmp.path());
    let c = start(cfg).await;
    let url = format!("https://127.0.0.1:{}/m.gguf", closed_port());
    let (_, r) = c.post("/api/download", json!({"url": url})).await;
    assert_eq!((&r["ok"], &r["note"]), (&json!(true), &json!("started")));
    let mut list = json!([]);
    for _ in 0..200 {
        list = c.get("/api/downloads").await;
        if list[0]["state"] != "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(
        list,
        json!([{"name": "m.gguf", "folder": "unet", "total": 0, "state": "failed", "gb": 0.0, "total_gb": 0.0}])
    );
}

#[tokio::test]
async fn music_jobs_through_a_mock_engine() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = config(tmp.path());
    let root = cfg.root.clone();
    let sent = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = sent.clone();
    let mock = Router::new()
        .route(
            "/release_task",
            post(move |body: Bytes| {
                let seen = seen.clone();
                async move {
                    let body = String::from_utf8_lossy(&body).into_owned();
                    if body.contains("reject me") {
                        return (StatusCode::BAD_REQUEST, Json(json!({"detail": "no"})));
                    }
                    seen.lock().unwrap().push(body);
                    (StatusCode::OK, Json(json!({"data": {"task_id": "t1"}})))
                }
            }),
        )
        .route(
            "/query_result",
            post(|| async {
                let result =
                    json!([{"file": "/v1/audio?path=out%2Fsong.mp3", "seed_value": "42,43"}])
                        .to_string();
                Json(json!({"data": [{"status": 1, "result": result}]}))
            }),
        )
        .route("/v1/audio", get(|| async { "SONG" }))
        .route(
            "/v1/init",
            post(|| async {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({"error": "no memory"})),
                )
            }),
        );
    cfg.ace_port = spawn(mock).await;
    cfg.ace_url = format!("http://127.0.0.1:{}", cfg.ace_port);
    let c = start(cfg).await;

    let (_, up) = c
        .post(
            "/api/music/upload",
            json!({"name": "my/../s ong?.MP3", "data": "aGVsbG8="}),
        )
        .await;
    let name = up["name"].as_str().unwrap();
    assert!(name.ends_with("_s ong_.mp3"), "{up}");
    assert_eq!(
        c.raw_get(up["url"].as_str().unwrap(), None)
            .await
            .text()
            .await
            .unwrap(),
        "hello"
    );
    assert_eq!(
        c.post("/api/music/upload", json!({"data": ""})).await.1["error"],
        "The file is empty."
    );

    let (_, r) = c
        .post(
            "/api/music/generate",
            json!({"prompt": "jazz", "title": "My Song!", "duration": "999", "seed": "-1"}),
        )
        .await;
    assert_eq!(r, json!({"ok": true, "job": "t1"}));
    let payload: Value = serde_json::from_str(&sent.lock().unwrap()[0]).unwrap();
    assert_eq!(
        (&payload["audio_duration"], &payload["use_random_seed"]),
        (&json!(240), &json!(true))
    );

    let done = c.get("/api/music/job?id=t1").await;
    assert_eq!(done["state"], "done", "{done}");
    let file = done["files"][0]["name"].as_str().unwrap();
    assert!(
        file.starts_with("My_Song_") && file.ends_with(".mp3"),
        "{file}"
    );
    assert_eq!(c.get("/api/music/job?id=t1").await, done, "saved once");
    let gallery = c.get("/api/gallery").await;
    assert_eq!(gallery.as_array().unwrap().len(), 1);
    assert_eq!(
        (&gallery[0]["prompt"], &gallery[0]["seed"]),
        (&json!("jazz"), &json!("42"))
    );

    let (_, r) = c
        .post(
            "/api/music/generate",
            json!({"mode": "cover", "ref": up["ref"]}),
        )
        .await;
    assert_eq!(r["ok"], true, "{r}");
    let form = sent.lock().unwrap()[1].clone();
    assert!(
        form.contains("name=\"src_audio\"") && form.contains("name=\"task_type\"\r\n\r\ncover")
    );
    assert!(!form.contains("audio_duration"));

    let (_, r) = c
        .post(
            "/api/music/generate",
            json!({"mode": "cover", "ref": "/media/out/../../x"}),
        )
        .await;
    assert!(r["error"]
        .as_str()
        .unwrap()
        .starts_with("Please add a song"));
    let (_, r) = c
        .post("/api/music/generate", json!({"prompt": "reject me"}))
        .await;
    assert_eq!(r["error"], "The music engine did not accept the job: no");
    assert_eq!(
        c.post("/api/music/generate", json!({})).await.1["ok"],
        false
    );

    assert_eq!(
        c.post("/api/music/model", json!({"model": "x"})).await.1["error"],
        "Unknown model."
    );
    assert_eq!(
        c.post("/api/music/model", json!({"model": "acestep-v15-xl-sft"}))
            .await
            .1["ok"],
        false
    );
    assert_eq!(
        c.post("/api/music/model", json!({"model": "acestep-v15-sft"}))
            .await
            .1["ok"],
        true
    );
    let mut switch = json!({});
    for _ in 0..100 {
        switch = c.get("/api/music/status").await["switch"].clone();
        if switch["state"] != "working" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        switch["error"],
        "The engine could not load this model: no memory"
    );
    assert_eq!(
        c.post("/api/music/start", json!({})).await.1["note"],
        "already running"
    );
    assert!(root.join("music_refs").is_dir());
}

#[tokio::test]
async fn music_engine_down() {
    let tmp = tempfile::tempdir().unwrap();
    let c = start(config(tmp.path())).await;
    assert_eq!(
        c.post("/api/launch/acestep", json!({})).await.1["ok"],
        false
    );
    assert!(c
        .post("/api/music/generate", json!({"prompt": "x"}))
        .await
        .1["error"]
        .as_str()
        .unwrap()
        .contains("not running"));
    assert!(
        c.post("/api/music/lyrics", json!({"idea": "x"})).await.1["error"]
            .as_str()
            .unwrap()
            .contains("LM Studio")
    );
    assert_eq!(
        c.post("/api/music/model", json!({"model": "acestep-v15-sft"}))
            .await
            .1["ok"],
        false
    );
}

#[tokio::test]
async fn cross_origin_post_is_refused() {
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = hub_portal::PortalConfig::default();
    cfg.root = dir.path().to_path_buf();
    let app = hub_portal::router(cfg.clone());
    let req = |origin: &str| Request::post("/api/gallery/delete").header("origin", origin)
        .header("content-type", "application/json").body(Body::from("{}")).unwrap();
    let r = app.clone().oneshot(req("https://evil.example")).await.unwrap();
    assert_eq!(r.status(), 403);
    let r = app.oneshot(req(&format!("http://127.0.0.1:{}", cfg.port))).await.unwrap();
    assert_ne!(r.status(), 403);
}
