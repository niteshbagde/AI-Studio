//! Search Hugging Face for model files. Downloading them reuses `/api/download`.

use serde_json::{json, Value};

use crate::util::{self, quote, round_to, text};
use crate::Portal;

fn fail(error: impl std::fmt::Display) -> Value {
    json!({"ok": false, "error": error.to_string()})
}

/// One part of a repository id or file path.
fn plain(part: &str) -> bool {
    util::is_plain_name(part) && !part.chars().any(char::is_control)
}

/// `owner/name`
fn is_repo(repo: &str) -> bool {
    let ok = |p: &str| {
        plain(p) && p.len() <= 96 && p.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    };
    matches!(repo.split_once('/'), Some((owner, name)) if ok(owner) && ok(name))
}

pub(crate) async fn search(app: &Portal, query: &str) -> Value {
    let query = query.trim();
    if query.is_empty() || query.len() > 100 {
        return fail("Type the name of a model to search for.");
    }
    let q: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    let url = format!(
        "{}/api/models?search={q}&filter=gguf&sort=downloads&limit=20",
        app.base.hf_url
    );
    let reply = match util::curl_json(&url).await {
        Ok(v) => v,
        Err(e) => return fail(format!("Hugging Face could not be reached: {e}")),
    };
    let Some(list) = reply.as_array() else {
        return fail("Hugging Face sent an unexpected reply.");
    };
    let models: Vec<Value> = list
        .iter()
        .filter(|m| is_repo(text(&m["id"])))
        .map(|m| {
            json!({"id": m["id"], "downloads": m["downloads"].as_u64().unwrap_or(0),
                   "likes": m["likes"].as_u64().unwrap_or(0)})
        })
        .collect();
    json!({"ok": true, "models": models})
}

pub(crate) async fn files(app: &Portal, repo: &str) -> Value {
    if !is_repo(repo) {
        return fail("That is not a Hugging Face repository name.");
    }
    let url = format!("{}/api/models/{repo}/tree/main?recursive=true", app.base.hf_url);
    let reply = match util::curl_json(&url).await {
        Ok(v) => v,
        Err(e) => return fail(format!("Hugging Face could not be reached: {e}")),
    };
    let Some(list) = reply.as_array() else {
        return fail("Hugging Face sent an unexpected reply.");
    };
    let files: Vec<Value> = list
        .iter()
        .filter(|f| f["type"] == "file")
        .filter_map(|f| {
            let path = text(&f["path"]);
            let lower = path.to_ascii_lowercase();
            let model = lower.ends_with(".gguf") || lower.ends_with(".safetensors");
            (model && path.split('/').all(plain)).then(|| {
                let size = f["size"].as_u64().unwrap_or(0);
                let encoded: Vec<String> = path.split('/').map(quote).collect();
                json!({"path": path, "gb": round_to(size as f64 / 1e9, 2),
                       "url": format!("https://huggingface.co/{repo}/resolve/main/{}", encoded.join("/"))})
            })
        })
        .collect();
    json!({"ok": true, "files": files})
}
