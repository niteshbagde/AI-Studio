//! AI chat: a llama-server sidecar or LM Studio, streamed to the page, and saved chats.

use std::collections::BTreeSet;
use std::convert::Infallible;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use hub_models::{LlamaServerSidecar, ModelInfo};
use serde_json::{json, Value};

use crate::util::{self, text};
use crate::{json_response, lock, ok_json, Portal, Shared};

#[derive(Default)]
pub(crate) struct Engine {
    state: Mutex<State>,
    /// One start or stop at a time, so there is never a second llama-server.
    pub(crate) op: tokio::sync::Mutex<()>,
}

#[derive(Default)]
struct State {
    sidecar: Option<LlamaServerSidecar>,
    ready: bool,
    vision: bool,
    closed: bool,
}

impl Engine {
    pub(crate) fn shutdown(&self) {
        let mut state = lock(&self.state);
        state.closed = true;
        if let Some(sidecar) = &mut state.sidecar {
            sidecar.kill_now();
        }
    }
}

fn fail(code: StatusCode, error: impl std::fmt::Display) -> Response {
    json_response(code, &json!({"ok": false, "error": error.to_string()}))
}

fn is_projector(m: &ModelInfo) -> bool {
    m.name.to_ascii_lowercase().contains("mmproj")
}

/// Loadable chat models and the projectors found beside them.
fn scan(app: &Portal) -> (Vec<ModelInfo>, Vec<ModelInfo>) {
    let (projectors, mut models): (Vec<_>, Vec<_>) = hub_models::discover(&app.cfg().model_dirs)
        .into_iter()
        .partition(is_projector);
    // A split model is loaded through its first part.
    models.retain(|m| !later_part(&m.name) && !is_embedding(m));
    (models, projectors)
}

/// `name-00002-of-00003`
fn later_part(name: &str) -> bool {
    let mut parts = name.rsplit('-');
    let (_, of, index) = (parts.next(), parts.next(), parts.next());
    of == Some("of") && index.is_some_and(|i| i.len() == 5 && i != "00001")
}

fn key(name: &str) -> String {
    name.to_ascii_lowercase()
        .replace("mmproj", "")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

/// The projector for `model`: in the same folder, and either sharing the start of its name
/// or with no other model there it could belong to.
fn projector<'a>(
    model: &ModelInfo,
    models: &[ModelInfo],
    projectors: &'a [ModelInfo],
) -> Option<&'a ModelInfo> {
    let dir = model.path.parent();
    let alone = models.iter().filter(|m| m.path.parent() == dir).count() == 1;
    let wanted = key(&model.name);
    let shared = |p: &ModelInfo| {
        key(&p.name)
            .chars()
            .zip(wanted.chars())
            .take_while(|(a, b)| a == b)
            .count()
    };
    projectors
        .iter()
        .filter(|p| p.path.parent() == dir && (alone || shared(p) >= 5))
        .max_by_key(|p| shared(p))
}

async fn lmstudio_models(app: &Portal) -> Option<Vec<String>> {
    let url = format!("{}/v1/models", app.cfg().lms_url);
    let reply = app
        .http
        .get(url)
        .timeout(Duration::from_secs(2))
        .send()
        .await;
    let v: Value = reply.ok()?.error_for_status().ok()?.json().await.ok()?;
    Some(
        v["data"]
            .as_array()?
            .iter()
            .filter_map(|m| m["id"].as_str())
            .filter(|id| !id.contains("embed"))
            .map(str::to_string)
            .collect(),
    )
}

/// The sidecar's state; asks `/health` while the model is still loading.
async fn engine(app: &Portal) -> Value {
    let (running, ready, port, model) = {
        let mut state = lock(&app.llm.state);
        let ready = state.ready;
        let Some(sidecar) = &mut state.sidecar else {
            return json!({"state": "stopped"});
        };
        (
            sidecar.is_running(),
            ready,
            sidecar.port,
            sidecar.model.clone(),
        )
    };
    if !running {
        return json!({"state": "failed", "model": model, "error":
            "llama-server stopped. Try fewer GPU layers or a smaller context."});
    }
    let ready = ready || {
        let url = format!("http://127.0.0.1:{port}/health");
        let reply = app
            .http
            .get(url)
            .timeout(Duration::from_secs(2))
            .send()
            .await;
        reply.is_ok_and(|r| r.status().is_success())
    };
    let mut state = lock(&app.llm.state);
    // The model may have been swapped while waiting for the reply.
    if state.sidecar.as_ref().is_some_and(|s| s.model == model) {
        state.ready = ready;
    }
    let sidecar = state.sidecar.as_ref();
    json!({"state": if ready { "ready" } else { "loading" }, "model": model,
        "vision": state.vision,
        "ngl": sidecar.map(|s| s.gpu_layers), "ctx": sidecar.map(|s| s.context_size)})
}

/// Sentence-embedding models cannot chat, so they are not offered.
fn is_embedding(m: &ModelInfo) -> bool {
    let path = m.path.to_string_lossy().to_lowercase();
    ["sentence-transformer", "embed", "bge-", "minilm", "nomic-embed"].iter().any(|k| path.contains(k))
}

/// Files named just "model" (llama.cpp / Jan layout) are shown by their folder name.
fn display_name(m: &ModelInfo) -> String {
    if m.name.eq_ignore_ascii_case("model") {
        if let Some(dir) = m.path.parent().and_then(|d| d.file_name()) {
            return dir.to_string_lossy().into_owned();
        }
    }
    m.name.clone()
}

pub(crate) async fn status(app: &Shared) -> Value {
    let scanned = app.clone();
    let (models, projectors) = tokio::task::spawn_blocking(move || scan(&scanned))
        .await
        .unwrap_or_default();
    let list: Vec<Value> = models
        .iter()
        .map(|m| {
            json!({"id": m.path, "name": display_name(m),
                "gb": util::round_to(m.size_bytes as f64 / 1e9, 1),
                "vision": projector(m, &models, &projectors).is_some()})
        })
        .collect();
    let lms = lmstudio_models(app).await;
    json!({"models": list, "engine": engine(app).await, "binary_found": app.cfg().llama_server.is_file(),
        "lmstudio": {"running": lms.is_some(), "models": lms.unwrap_or_default()}})
}

pub(crate) async fn unload(app: &Portal) -> Result<(), String> {
    let old = lock(&app.llm.state).sidecar.take();
    lock(&app.llm.state).ready = false;
    match old {
        // Waits for the exit, which frees the port and the graphics memory.
        Some(mut sidecar) => sidecar.stop().await.map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

/// Starts llama-server and returns at once; `/api/llm/status` says when it is ready.
pub(crate) async fn start(app: &Shared, body: &Value) -> Response {
    let number = |k: &str, default: u32, min: u32, max: u32| match &body[k] {
        Value::Null => Ok(default),
        v => util::float(v)
            .filter(|n| n.fract() == 0.0 && *n >= f64::from(min) && *n <= f64::from(max))
            .map(|n| n as u32)
            .ok_or_else(|| format!("{k} must be a whole number from {min} to {max}")),
    };
    let (ngl, ctx) = match (number("ngl", 99, 0, 999), number("ctx", 4096, 256, 262_144)) {
        (Ok(ngl), Ok(ctx)) => (ngl, ctx),
        (Err(e), _) | (_, Err(e)) => return fail(StatusCode::BAD_REQUEST, e),
    };
    let _op = app.llm.op.lock().await;
    // Only a discovered file can be loaded, not any path the page sends.
    let (models, projectors) = scan(app);
    let wanted = Path::new(text(&body["model"]));
    let Some(model) = models.iter().find(|m| m.path == wanted) else {
        return fail(StatusCode::BAD_REQUEST, "unknown model");
    };
    if let Err(e) = unload(app).await {
        return fail(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    let port = app.cfg().llama_port;
    // Otherwise a leftover server there would answer /health for the new model.
    if util::port_open(port).await {
        return fail(
            StatusCode::CONFLICT,
            format!("port {port} is already in use; close the other llama-server first"),
        );
    }
    let mut sidecar = LlamaServerSidecar::new(app.cfg().llama_server, model.path.clone(), port, ngl, ctx);
    let mmproj = projector(model, &models, &projectors);
    if let Some(p) = mmproj {
        sidecar.extra_args = vec![OsString::from("--mmproj"), p.path.clone().into()];
    }
    let mut state = lock(&app.llm.state);
    if state.closed {
        return fail(StatusCode::CONFLICT, "the app is closing");
    }
    if let Err(e) = sidecar.start() {
        return fail(StatusCode::BAD_REQUEST, e);
    }
    state.vision = mmproj.is_some();
    state.sidecar = Some(sidecar);
    ok_json(json!({"ok": true}))
}

pub(crate) async fn stop(app: &Shared) -> Response {
    let _op = app.llm.op.lock().await;
    match unload(app).await {
        Ok(()) => ok_json(json!({"ok": true})),
        Err(e) => fail(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

/// Keeps only roles, text and inline images, so a message cannot make the engine fetch a URL.
fn messages(v: &Value) -> Result<(Vec<Value>, bool), &'static str> {
    let list = v
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("no messages")?;
    let mut images = false;
    let mut out = Vec::new();
    for m in list {
        let role = text(&m["role"]);
        if !["system", "user", "assistant"].contains(&role) {
            return Err("bad role");
        }
        let content = match &m["content"] {
            Value::String(s) => json!(s),
            Value::Array(parts) => {
                let mut clean = Vec::new();
                for p in parts {
                    let url = text(&p["image_url"]["url"]);
                    match text(&p["type"]) {
                        "text" => clean.push(json!({"type": "text", "text": text(&p["text"])})),
                        "image_url" if url.starts_with("data:image/") => {
                            images = true;
                            clean.push(json!({"type": "image_url", "image_url": {"url": url}}));
                        }
                        _ => return Err("only text and attached images are allowed"),
                    }
                }
                json!(clean)
            }
            _ => return Err("bad content"),
        };
        out.push(json!({"role": role, "content": content}));
    }
    Ok((out, images))
}

/// Passes the engine's server-sent events through, one network chunk at a time.
pub(crate) async fn stream(app: &Shared, body: &Value) -> Response {
    let (messages, images) = match messages(&body["messages"]) {
        Ok(m) => m,
        Err(e) => return fail(StatusCode::BAD_REQUEST, e),
    };
    let mut request = json!({"messages": messages, "stream": true});
    if let Some(t) = util::float(&body["temperature"]) {
        request["temperature"] = json!(t);
    }
    let base = match text(&body["engine"]) {
        "lmstudio" => {
            let Some(models) = lmstudio_models(app).await else {
                return fail(StatusCode::CONFLICT, "LM Studio's server is not running");
            };
            let wanted = text(&body["model"]);
            let model = if wanted.is_empty() {
                models.first().map(String::as_str)
            } else {
                Some(wanted)
            };
            let Some(model) = model else {
                return fail(StatusCode::CONFLICT, "LM Studio has no model to use");
            };
            request["model"] = json!(model);
            app.cfg().lms_url.clone()
        }
        "llama" => {
            let engine = engine(app).await;
            if engine["state"] != "ready" {
                return fail(
                    StatusCode::CONFLICT,
                    "the built-in model is not ready; start it first",
                );
            }
            if images && engine["vision"] != true {
                return fail(
                    StatusCode::BAD_REQUEST,
                    "this model cannot read pictures (no mmproj file beside it)",
                );
            }
            format!("http://127.0.0.1:{}", app.cfg().llama_port)
        }
        _ => return fail(StatusCode::BAD_REQUEST, "unknown engine"),
    };
    let url = format!("{base}/v1/chat/completions");
    let upstream = match app.http.post(url).json(&request).send().await {
        Ok(r) => r,
        Err(e) => return fail(StatusCode::BAD_GATEWAY, e),
    };
    if !upstream.status().is_success() {
        let status = upstream.status();
        let body = upstream.text().await.unwrap_or_default();
        let parsed: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        let reason = parsed["error"]["message"]
            .as_str()
            .or(parsed["error"].as_str())
            .unwrap_or(&body);
        return fail(
            StatusCode::BAD_GATEWAY,
            format!("engine error {status}: {reason}"),
        );
    }
    let chunks = futures_util::stream::unfold(Some(upstream), |upstream| async move {
        let mut upstream = upstream?;
        match upstream.chunk().await {
            Ok(Some(bytes)) => Some((Ok::<_, Infallible>(bytes), Some(upstream))),
            Ok(None) => None,
            Err(e) => {
                let error = json!({"error": {"message": format!("the reply broke off: {e}")}});
                Some((Ok(Bytes::from(format!("\n\ndata: {error}\n\n"))), None))
            }
        }
    });
    (
        [
            (header::CONTENT_TYPE, "text/event-stream"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        Body::from_stream(chunks),
    )
        .into_response()
}

fn chat_dir(app: &Portal) -> PathBuf {
    app.base.root.join("Chats")
}

/// The file of a chat; ids are limited so they cannot name anything else.
fn chat_file(app: &Portal, id: &str) -> Option<PathBuf> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| chat_dir(app).join(format!("{id}.json")))
}

fn read_chat(file: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

/// Newest first.
pub(crate) fn list(app: &Portal) -> Value {
    let mut chats = BTreeSet::new();
    for entry in std::fs::read_dir(chat_dir(app))
        .into_iter()
        .flatten()
        .flatten()
    {
        let path = entry.path();
        let id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if chat_file(app, id).as_ref() != Some(&path) {
            continue;
        }
        if let Some(chat) = read_chat(&path) {
            let time = chat["updated"].as_u64().unwrap_or(0);
            chats.insert((
                std::cmp::Reverse(time),
                id.to_string(),
                text(&chat["title"]).to_string(),
            ));
        }
    }
    chats
        .into_iter()
        .map(|(time, id, title)| json!({"id": id, "title": title, "updated": time.0}))
        .collect()
}

pub(crate) fn load(app: &Portal, id: &str) -> Response {
    match chat_file(app, id).as_deref().and_then(read_chat) {
        Some(chat) => ok_json(chat),
        None => fail(StatusCode::NOT_FOUND, "no such chat"),
    }
}

pub(crate) fn save(app: &Portal, body: &Value) -> Response {
    let id = match text(&body["id"]) {
        "" => uuid::Uuid::new_v4().simple().to_string(),
        id => id.to_string(),
    };
    let Some(file) = chat_file(app, &id) else {
        return fail(StatusCode::BAD_REQUEST, "bad chat id");
    };
    if !body["messages"].is_array() {
        return fail(StatusCode::BAD_REQUEST, "no messages");
    }
    let title: String = text(&body["title"]).chars().take(80).collect();
    let updated = util::mtime_secs(std::time::SystemTime::now()) as u64;
    let chat = json!({"id": id, "title": title, "updated": updated, "messages": body["messages"]});
    let saved = std::fs::create_dir_all(chat_dir(app))
        .and_then(|()| util::write_atomic(&file, chat.to_string().as_bytes()));
    match saved {
        Ok(()) => ok_json(json!({"ok": true, "id": id})),
        Err(e) => fail(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

/// Moves the chat to `Chats/_Trash`, so it can be got back.
pub(crate) fn delete(app: &Portal, body: &Value) -> Response {
    let id = text(&body["id"]);
    let Some(file) = chat_file(app, id).filter(|f| f.is_file()) else {
        return fail(StatusCode::NOT_FOUND, "no such chat");
    };
    let trash = chat_dir(app).join("_Trash");
    let moved = std::fs::create_dir_all(&trash).and_then(|()| {
        std::fs::rename(
            &file,
            util::free_name(&trash, &format!("chat_{id}"), ".json"),
        )
    });
    match moved {
        Ok(()) => ok_json(json!({"ok": true})),
        Err(e) => fail(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}
