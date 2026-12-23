//! The local web server behind Local AI Studio: its pages and the API they use.

mod chat;
mod code;
mod config;
mod engine;
mod gallery;
mod hf;
mod manager;
mod music;
mod settings;
mod studio;
mod util;

use std::collections::HashMap;
use std::io::SeekFrom;
use std::sync::{Arc, Mutex, MutexGuard};

use axum::body::{to_bytes, Body};
use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Router;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use config::Asset;
pub use config::{AppSpec, PortalConfig};

/// Uploads arrive as base64 inside JSON.
const MAX_BODY: usize = 512 * 1024 * 1024;

pub(crate) struct Portal {
    /// Without the user's settings; use `cfg()` for anything they can change.
    base: PortalConfig,
    engine_download: Mutex<Value>,
    http: reqwest::Client,
    /// Serialises read-modify-write of gallery_meta.json.
    meta_lock: Mutex<()>,
    pending: Mutex<HashMap<String, Value>>,
    finished: Mutex<HashMap<String, Vec<String>>>,
    downloads: Mutex<Vec<manager::Download>>,
    launch: Mutex<serde_json::Map<String, Value>>,
    music: Mutex<music::Music>,
    /// Stops two polls of one finished job from saving the song twice.
    saving: tokio::sync::Mutex<()>,
    llm: chat::Engine,
    edits: Mutex<code::Edits>,
}

type Shared = Arc<Portal>;

impl Portal {
    fn cfg(&self) -> PortalConfig {
        self.base.with_settings()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn json_response(code: StatusCode, v: &Value) -> Response {
    (
        code,
        [(header::CONTENT_TYPE, "application/json")],
        v.to_string(),
    )
        .into_response()
}

fn ok_json(v: Value) -> Response {
    json_response(StatusCode::OK, &v)
}

fn not_found() -> Response {
    (StatusCode::NOT_FOUND, "Not found").into_response()
}

pub fn router(cfg: PortalConfig) -> Router {
    build(cfg).0
}

/// Lets the host stop child processes when it exits without unwinding.
pub struct PortalHandle(Shared);

impl PortalHandle {
    /// Kills llama-server and refuses to start another.
    pub fn shutdown(&self) {
        self.0.llm.shutdown();
    }
}

pub fn build(cfg: PortalConfig) -> (Router, PortalHandle) {
    let portal = Arc::new(Portal {
        base: cfg,
        engine_download: Mutex::new(json!({"state": "idle", "msg": ""})),
        http: reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap_or_default(),
        meta_lock: Mutex::default(),
        pending: Mutex::default(),
        finished: Mutex::default(),
        downloads: Mutex::default(),
        launch: Mutex::default(),
        music: Mutex::default(),
        saving: tokio::sync::Mutex::default(),
        llm: chat::Engine::default(),
        edits: Mutex::default(),
    });
    let router = Router::new().fallback(handle).with_state(portal.clone());
    (router, PortalHandle(portal))
}

/// Serve on an already bound listener. Binding first lets the caller open a window right away.
pub async fn serve(listener: std::net::TcpListener, cfg: PortalConfig) -> std::io::Result<()> {
    serve_router(listener, router(cfg)).await
}

pub async fn serve_router(listener: std::net::TcpListener, router: Router) -> std::io::Result<()> {
    listener.set_nonblocking(true)?;
    let listener = tokio::net::TcpListener::from_std(listener)?;
    axum::serve(listener, router).await
}

/// Browsers send Origin on cross-site POSTs; refuse any that is not this portal,
/// so a web page cannot delete gallery items or launch apps. No Origin (curl, tests) is allowed.
fn same_origin(headers: &HeaderMap, port: u16) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else { return true };
    let Ok(origin) = origin.to_str() else { return false };
    [format!("http://127.0.0.1:{port}"), format!("http://localhost:{port}")]
        .iter()
        .any(|o| o == origin)
}

/// A page that rebinds its own domain to 127.0.0.1 is "same origin" to the browser, but still
/// sends that domain as Host. Refusing it keeps chats and workspace files private.
fn local_host(headers: &HeaderMap) -> bool {
    let Some(host) = headers.get(header::HOST) else { return true };
    let Ok(host) = host.to_str() else { return false };
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    name == "127.0.0.1" || name == "localhost"
}

/// Chats and the workspace, whether reached through the API or as saved files.
fn private(path: &str) -> bool {
    let path = util::unquote(path).to_ascii_lowercase();
    ["/api/code", "/api/llm", "/api/settings", "/api/engine"]
        .iter()
        .any(|p| path.starts_with(p))
        || path.ends_with("settings.json")
        || path.contains("chat") && !path.ends_with("/chat.js")
}

async fn handle(State(app): State<Shared>, req: Request) -> Response {
    let (parts, body) = req.into_parts();
    let path = parts.uri.path();
    if private(path) && !local_host(&parts.headers) {
        return json_response(
            StatusCode::FORBIDDEN,
            &json!({"ok": false, "error": "unknown host refused"}),
        );
    }
    match parts.method {
        Method::GET => get(&app, path, parts.uri.query().unwrap_or(""), &parts.headers).await,
        Method::HEAD => static_file(&app, path).await,
        Method::POST => {
            if !same_origin(&parts.headers, app.base.port) {
                return json_response(
                    StatusCode::FORBIDDEN,
                    &json!({"ok": false, "error": "cross-origin request refused"}),
                );
            }
            let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
                return json_response(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    &json!({"ok": false, "error": "too big"}),
                );
            };
            let body = if bytes.is_empty() {
                Ok(json!({}))
            } else {
                serde_json::from_slice::<Value>(&bytes)
            };
            match body {
                Ok(body) if body.is_object() => post(&app, path, &body).await,
                _ => json_response(
                    StatusCode::BAD_REQUEST,
                    &json!({"ok": false, "error": "bad JSON"}),
                ),
            }
        }
        _ => StatusCode::NOT_IMPLEMENTED.into_response(),
    }
}

/// Run file-system heavy work off the async workers.
async fn blocking(app: &Shared, f: impl FnOnce(&Portal) -> Value + Send + 'static) -> Response {
    let app = app.clone();
    match tokio::task::spawn_blocking(move || f(&app)).await {
        Ok(v) => ok_json(v),
        Err(e) => json_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            &json!({"ok": false, "error": e.to_string()}),
        ),
    }
}

/// The first non-empty value of a query parameter.
fn param(query: &str, name: &str) -> String {
    url::form_urlencoded::parse(query.as_bytes())
        .find(|(k, v)| k == name && !v.is_empty())
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default()
}

async fn get(app: &Shared, path: &str, query: &str, headers: &HeaderMap) -> Response {
    if path.starts_with("/media/") {
        return media(app, path, headers).await;
    }
    match path {
        "/api/status" => return ok_json(manager::status(app).await),
        "/api/gallery" => return blocking(app, gallery::list).await,
        "/api/studio/presets" => {
            return match studio::presets(app) {
                Ok(v) => ok_json(Value::Array(v)),
                Err(e) => json_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &json!({"ok": false, "error": e}),
                ),
            }
        }
        "/api/catalog" => return blocking(app, manager::catalog).await,
        "/api/downloads" => return ok_json(manager::download_status(app)),
        "/api/launchstate" => return ok_json(Value::Object(lock(&app.launch).clone())),
        "/api/folders" => return ok_json(json!(manager::FOLDERS)),
        "/api/music/status" => return ok_json(music::status(app).await),
        "/api/music/job" => {
            let id = param(query, "id");
            return ok_json(music::job(app, &id).await);
        }
        "/api/music/models" => return ok_json(music::models(app).await),
        "/api/music/refs" => return ok_json(music::refs(app)),
        "/api/models" => return blocking(app, manager::list_models).await,
        "/api/checkpoints" => return blocking(app, manager::checkpoints).await,
        "/api/llm/status" => return ok_json(chat::status(app).await),
        "/api/settings" => return ok_json(settings::get(app)),
        "/api/engine/status" => return ok_json(engine::status(app)),
        "/api/hf/search" => return ok_json(hf::search(app, &param(query, "q")).await),
        "/api/hf/files" => return ok_json(hf::files(app, &param(query, "repo")).await),
        "/api/chats" => return blocking(app, chat::list).await,
        _ => {}
    }
    if let Some(id) = path.strip_prefix("/api/chats/") {
        return chat::load(app, id);
    }
    if path.starts_with("/api/code/") {
        return code::get(app, path, query).await;
    }
    if path.starts_with("/api/studio/status/") {
        let id = path.rsplit('/').next().unwrap_or("");
        return ok_json(studio::status(app, id).await);
    }
    if let Some(name) = path.strip_prefix("/api/music/ref/") {
        return match music::ref_file(app, name) {
            Some(file) => match tokio::fs::read(&file).await {
                Ok(data) => {
                    let mime = content_type(&file).unwrap_or("audio/mpeg");
                    ([(header::CONTENT_TYPE, mime)], data).into_response()
                }
                Err(_) => json_response(
                    StatusCode::NOT_FOUND,
                    &json!({"ok": false, "error": "not found"}),
                ),
            },
            None => json_response(
                StatusCode::NOT_FOUND,
                &json!({"ok": false, "error": "not found"}),
            ),
        };
    }
    static_file(app, path).await
}

async fn post(app: &Shared, path: &str, body: &Value) -> Response {
    match path {
        "/api/chat" => return chat::stream(app, body).await,
        "/api/chats/save" => return chat::save(app, body),
        "/api/chats/delete" => return chat::delete(app, body),
        "/api/llm/start" => return chat::start(app, body).await,
        "/api/llm/stop" => return chat::stop(app).await,
        "/api/settings" => return ok_json(settings::save(app, body)),
        "/api/engine/download" => return ok_json(engine::start(app)),
        _ if path.starts_with("/api/code/") => return code::post(app, path, body).await,
        _ => {}
    }
    let reply = match path {
        "/api/studio/generate" => studio::generate(app, body).await,
        "/api/studio/upload" => studio::upload(app, body).await,
        "/api/gallery/delete" => {
            return {
                let body = body.clone();
                blocking(
                    app,
                    move |a| json!({"ok": true, "deleted": gallery::delete(a, &body["rels"])}),
                )
                .await
            }
        }
        "/api/gallery/fav" => {
            json!({"ok": gallery::favourite(app, util::text(&body["rel"]), util::truthy(&body["on"]))})
        }
        "/api/gallery/open/trash" => manager::opened(&app.cfg().outputs().join("_Trash")),
        "/api/gallery/open/out" => manager::opened(&app.cfg().outputs()),
        "/api/download" => manager::start_download(app, body).await,
        "/api/music/start" | "/api/launch/acestep" => music::start(app).await,
        "/api/music/stop" => music::stop(app).await,
        "/api/music/generate" => music::generate(app, body).await,
        "/api/music/upload" => music::upload(app, body),
        "/api/music/model" => music::switch_model(app, body).await,
        "/api/music/lyrics" => music::lyrics(app, body).await,
        _ => {
            if path.starts_with("/api/openfolder/") {
                if let Some(dir) = manager::folder(&app.cfg(), path.rsplit('/').next().unwrap_or(""))
                {
                    return ok_json(manager::opened(&dir));
                }
            }
            if path.starts_with("/api/launch/") {
                let (code, v) = manager::launch(app, path.rsplit('/').next().unwrap_or("")).await;
                return json_response(code, &v);
            }
            return json_response(StatusCode::NOT_FOUND, &json!({"ok": false}));
        }
    };
    ok_json(reply)
}

fn content_type(path: &std::path::Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "html" | "htm" => "text/html",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "json" => "application/json",
        "txt" | "md" | "obj" => "text/plain",
        "svg" => "image/svg+xml",
        "ico" => "image/vnd.microsoft.icon",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "ogg" | "opus" => "audio/ogg",
        "aac" => "audio/aac",
        "m4a" => "audio/mp4",
        "glb" => "model/gltf-binary",
        "gltf" => "model/gltf+json",
        "dae" => "model/vnd.collada+xml",
        "wasm" => "application/wasm",
        _ => return None,
    })
}

async fn static_file(app: &Shared, path: &str) -> Response {
    let typed = |file: &std::path::Path, len: u64| {
        [
            (
                header::CONTENT_TYPE,
                content_type(file)
                    .unwrap_or("application/octet-stream")
                    .to_string(),
            ),
            (header::CONTENT_LENGTH, len.to_string()),
            (header::CACHE_CONTROL, "no-cache".to_string()),
        ]
    };
    let file = match app.base.find_asset(&util::unquote(path)) {
        Some(Asset::File(file)) => file,
        Some(Asset::Built(name, data)) => {
            return (typed(&name, data.len() as u64), data).into_response()
        }
        None => return not_found(),
    };
    let Ok(open) = tokio::fs::File::open(&file).await else {
        return not_found();
    };
    let Ok(meta) = open.metadata().await else {
        return not_found();
    };
    (
        typed(&file, meta.len()),
        Body::from_stream(tokio_util::io::ReaderStream::new(open)),
    )
        .into_response()
}

/// `/media/out/<relative path>` with HTTP Range support so videos can be skipped through.
async fn media(app: &Shared, path: &str, headers: &HeaderMap) -> Response {
    let rel = path
        .strip_prefix("/media/out/")
        .map(util::unquote)
        .unwrap_or_default();
    let file = match util::safe_join(&app.cfg().outputs(), &rel) {
        Some(f) if !rel.is_empty() && f.is_file() => f,
        _ => return not_found(),
    };
    let Ok(mut open) = tokio::fs::File::open(&file).await else {
        return not_found();
    };
    let Ok(size) = open.metadata().await.map(|m| m.len() as i64) else {
        return not_found();
    };
    let range = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let (start, end, partial) = parse_range(range, size);
    if start > end || start >= size || start < 0 {
        return (
            StatusCode::RANGE_NOT_SATISFIABLE,
            [(header::CONTENT_RANGE, format!("bytes */{size}"))],
        )
            .into_response();
    }
    if open.seek(SeekFrom::Start(start as u64)).await.is_err() {
        return not_found();
    }
    let len = end - start + 1;
    let mut res =
        Body::from_stream(tokio_util::io::ReaderStream::new(open.take(len as u64))).into_response();
    let mut set = |name: header::HeaderName, value: String| {
        if let Ok(value) = value.parse() {
            res.headers_mut().insert(name, value);
        }
    };
    set(
        header::CONTENT_TYPE,
        content_type(&file)
            .unwrap_or("application/octet-stream")
            .into(),
    );
    set(header::ACCEPT_RANGES, "bytes".into());
    set(header::CONTENT_LENGTH, len.to_string());
    set(header::CACHE_CONTROL, "no-cache".into());
    if partial {
        set(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}"));
        *res.status_mut() = StatusCode::PARTIAL_CONTENT;
    }
    res
}

/// (start, end inclusive, partial). Anything unparsable means the whole file, as in Python.
fn parse_range(range: &str, size: i64) -> (i64, i64, bool) {
    let whole = (0, size - 1, false);
    let Some(spec) = range.strip_prefix("bytes=") else {
        return whole;
    };
    let (a, b) = spec.split_once('-').unwrap_or((spec, ""));
    let num = |s: &str| s.trim().parse::<i64>().ok();
    if a.is_empty() {
        return match num(b) {
            Some(n) => (size.saturating_sub(n).max(0), size - 1, true),
            None => whole,
        };
    }
    let Some(start) = num(a) else {
        return whole;
    };
    if b.is_empty() {
        return (start, size - 1, true);
    }
    match num(b) {
        Some(end) => (start, end.min(size - 1), true),
        None => whole,
    }
}
