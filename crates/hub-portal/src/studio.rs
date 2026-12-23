//! studio_api.py: (preset + prompt + a few options) -> a ComfyUI job.

use std::fs;
use std::path::Path;
use std::time::Duration;

use base64::Engine;
use serde_json::{json, Map, Value};

use crate::util::{self, text, truthy};
use crate::{gallery, lock, Portal, Shared};

fn load_json(app: &Portal, name: &str) -> Result<Value, String> {
    let s = app
        .base
        .read_asset(&format!("workflows/{name}"))
        .ok_or_else(|| format!("workflows/{name} is missing"))?;
    serde_json::from_str(&s).map_err(|e| format!("workflows/{name}: {e}"))
}

pub(crate) fn presets(app: &Portal) -> Result<Vec<Value>, String> {
    let Value::Array(mut items) = load_json(app, "presets.json")? else {
        return Err("presets.json is not a list".into());
    };
    for item in &mut items {
        let available = item["file"]
            .as_str()
            .is_some_and(|f| app.base.find_asset(&format!("workflows/{f}")).is_some());
        if let Some(o) = item.as_object_mut() {
            o.insert("available".into(), json!(available));
        }
    }
    Ok(items)
}

/// Python `int(v)`, ignoring missing/invalid values and zero.
fn int(v: &Value) -> Option<i64> {
    let n = match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(i64::from(*b)),
        _ => None,
    };
    n.filter(|n| *n != 0)
}

fn num(v: &Value) -> Option<f64> {
    util::float(v).filter(|f| *f != 0.0 && f.is_finite())
}

/// Follow positive/negative links through conditioning nodes until a CLIPTextEncode is reached.
fn clip_for(wf: &Map<String, Value>, link: &Value, key: &str) -> Option<String> {
    let id_of = |l: &Value| match &l[0] {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    };
    let mut id = id_of(link)?;
    for _ in 0..4 {
        let node = wf.get(&id)?;
        if node["class_type"] == "CLIPTextEncode" {
            return Some(id);
        }
        let next = &node["inputs"][key];
        if !next.is_array() {
            return None;
        }
        id = id_of(next)?;
    }
    None
}

fn random_seed() -> i64 {
    (uuid::Uuid::new_v4().as_u128() % u128::from(u32::MAX)) as i64 + 1
}

fn build(app: &Portal, p: &Value) -> Result<(Value, Value, i64), String> {
    let preset = presets(app)?
        .into_iter()
        .find(|x| x["id"] == p["preset"])
        .ok_or("unknown preset")?;
    let mut wf = load_json(app, text(&preset["file"]))?;
    let nodes = wf.as_object_mut().ok_or("workflow is not an object")?;
    let [w, h, steps, length] = ["width", "height", "steps", "length"].map(|k| int(&p[k]));
    let seed = int(&p["seed"]).unwrap_or_else(random_seed);
    let prompt = text(&p["prompt"]).trim().to_string();
    let negative = text(&p["negative"]).trim().to_string();
    let ids: Vec<String> = nodes.keys().cloned().collect();
    let mut texts: Vec<(String, String)> = Vec::new();
    for id in ids {
        let class = text(&nodes[&id]["class_type"]).to_string();
        let ins = nodes[&id]["inputs"]
            .as_object()
            .ok_or("workflow node without inputs")?
            .clone();
        let mut new = ins.clone();
        let mut set = |k: &str, v: Value| {
            new.insert(k.to_string(), v);
        };
        if ins.contains_key("width") && ins.contains_key("height") {
            if let Some(w) = w {
                set("width", json!(w));
            }
            if let Some(h) = h {
                set("height", json!(h));
            }
        }
        if let (true, Some(s)) = (class == "KSampler" || class == "Flux2Scheduler", steps) {
            set("steps", json!(s));
        }
        if let (true, Some(d)) = (class == "KSampler", num(&p["denoise"])) {
            set("denoise", json!(d));
        }
        if let (true, Some(s)) = (class == "ImageScaleBy", num(&p["scale"])) {
            set("scale_by", json!(s));
        }
        if let (true, Some(g)) = (class == "TripoSRSampler", int(&p["geometry_resolution"])) {
            set("geometry_resolution", json!(g));
        }
        if let (true, Some(l)) = (ins.contains_key("length"), length) {
            set("length", json!(l));
        }
        for k in ["seed", "noise_seed"] {
            if ins.get(k).is_some_and(|v| !v.is_array()) {
                set(k, json!(seed));
            }
        }
        if class == "LoadImage" && truthy(&p["image"]) {
            set("image", p["image"].clone());
        }
        if class == "KSampler" || class == "CFGGuider" {
            for (side, wanted) in [("positive", &prompt), ("negative", &negative)] {
                let link = ins.get(side).ok_or_else(|| format!("'{side}'"))?;
                if let (false, Some(target)) = (wanted.is_empty(), clip_for(nodes, link, side)) {
                    texts.push((target, wanted.clone()));
                }
            }
        }
        nodes[&id]["inputs"] = Value::Object(new);
    }
    for (id, value) in texts {
        nodes[&id]["inputs"]["text"] = json!(value);
    }
    Ok((wf, preset, seed))
}

/// The readable part of a ComfyUI validation error.
fn comfy_error(code: u16, body: &Value) -> String {
    let mut parts = Vec::new();
    for node in body["node_errors"]
        .as_object()
        .into_iter()
        .flat_map(|o| o.values())
    {
        for e in node["errors"].as_array().into_iter().flatten() {
            parts.push(format!(
                "{}: {} {}",
                text(&node["class_type"]),
                text(&e["message"]),
                text(&e["extra_info"]["input_name"])
            ));
        }
    }
    let msg = if !parts.is_empty() {
        parts.join("; ")
    } else if let Some(m) = body["error"]["message"].as_str() {
        m.to_string()
    } else {
        format!("HTTP {code}")
    };
    msg.chars().take(400).collect()
}

pub(crate) async fn generate(app: &Shared, body: &Value) -> Value {
    let unreachable = |e: String| json!({"ok": false, "error": format!("ComfyUI not reachable or bad request: {e}")});
    let (wf, preset, seed) = match build(app, body) {
        Ok(x) => x,
        Err(e) => return unreachable(e),
    };
    if truthy(&preset["needs_image"]) && !truthy(&body["image"]) {
        return json!({"ok": false, "error": "This preset needs an input image."});
    }
    let sent = app
        .http
        .post(format!("{}/prompt", app.base.comfy_url))
        .timeout(Duration::from_secs(30))
        .json(&json!({"prompt": wf, "client_id": "studio"}))
        .send()
        .await;
    let res = match sent {
        Ok(r) => r,
        Err(e) => return unreachable(e.to_string()),
    };
    let status = res.status();
    let reply: Result<Value, _> = res.json().await;
    if status.is_client_error() || status.is_server_error() {
        return json!({"ok": false, "error": comfy_error(status.as_u16(), &reply.unwrap_or_default())});
    }
    let id = match reply {
        Ok(v) => match v["prompt_id"].as_str() {
            Some(id) => id.to_string(),
            None => return unreachable("'prompt_id'".into()),
        },
        Err(e) => return unreachable(e.to_string()),
    };
    lock(&app.pending).insert(
        id.clone(),
        json!({"template": preset["title"], "preset": preset["id"], "prompt": text(&body["prompt"]).trim(),
               "seed": seed, "time": util::mtime_secs(std::time::SystemTime::now())}),
    );
    json!({"ok": true, "id": id, "seed": seed})
}

async fn comfy_get(app: &Portal, path: &str) -> Result<Value, reqwest::Error> {
    let url = format!("{}{path}", app.base.comfy_url);
    app.http
        .get(url)
        .timeout(Duration::from_secs(30))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await
}

pub(crate) async fn status(app: &Shared, pid: &str) -> Value {
    let failed = |e: reqwest::Error| json!({"state": "error", "msg": e.to_string()});
    let history = match comfy_get(app, &format!("/history/{pid}")).await {
        Ok(h) => h,
        Err(e) => return failed(e),
    };
    let Some(entry) = history.get(pid) else {
        let queue = match comfy_get(app, "/queue").await {
            Ok(q) => q,
            Err(e) => return failed(e),
        };
        let running = queue["queue_running"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x[1] == pid));
        return json!({"state": if running { "running" } else { "queued" }});
    };
    if entry["status"]["status_str"] == "error" {
        let last = entry["status"]["messages"]
            .as_array()
            .and_then(|m| m.iter().rev().find(|x| x[0] == "execution_error"));
        let msg = last
            .and_then(|x| x[1]["exception_message"].as_str())
            .unwrap_or("error");
        return json!({"state": "error", "msg": msg.chars().take(400).collect::<String>()});
    }
    let outputs = entry["outputs"].clone();
    fetch_missing(app, pid, &outputs).await;
    let (app, pid) = (app.clone(), pid.to_string());
    match tokio::task::spawn_blocking(move || gallery::finalize(&app, &pid, &outputs)).await {
        Ok(files) => json!({"state": "done", "files": files}),
        Err(e) => json!({"state": "error", "msg": e.to_string()}),
    }
}

/// A ComfyUI that was not started from here writes to its own folder, so copy the results over.
async fn fetch_missing(app: &Portal, pid: &str, outputs: &Value) {
    if lock(&app.finished).contains_key(pid) {
        return;
    }
    let dir = app.cfg().outputs();
    let mut files = Vec::new();
    for node in outputs.as_object().into_iter().flatten() {
        for list in node.1.as_object().into_iter().flatten() {
            files.extend(list.1.as_array().into_iter().flatten().cloned());
        }
    }
    for f in &files {
        let (name, sub) = (text(&f["filename"]), text(&f["subfolder"]));
        let kind = text(&f["type"]);
        if !util::is_plain_name(name) || !(kind.is_empty() || kind == "output") {
            continue;
        }
        let Some(folder) = util::safe_join(&dir, sub) else {
            continue;
        };
        let dest = folder.join(name);
        if dest.exists() {
            continue;
        }
        let query: String = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs([("filename", name), ("subfolder", sub), ("type", "output")])
            .finish();
        // Left out on failure; the gallery simply will not have it.
        let _ = save_view(app, &query, &folder, &dest).await;
    }
}

async fn save_view(app: &Portal, query: &str, folder: &Path, dest: &Path) -> Option<()> {
    let url = format!("{}/view?{query}", app.base.comfy_url);
    let reply = app.http.get(url).timeout(Duration::from_secs(120)).send().await;
    let data = reply.ok()?.error_for_status().ok()?.bytes().await.ok()?;
    fs::create_dir_all(folder).ok()?;
    util::write_atomic(dest, &data).ok()
}

pub(crate) fn decode_base64(data: &str) -> Option<Vec<u8>> {
    // Like Python's non-validating decoder, skip anything outside the alphabet.
    let clean: String = data
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "+/=".contains(*c))
        .collect();
    base64::engine::general_purpose::STANDARD.decode(clean).ok()
}

/// Cut the object out with rembg (TripoSG venv). Falls back to the original picture.
async fn rembg(app: &Portal, data: Vec<u8>) -> Vec<u8> {
    let engines = app.cfg().root.join("engines");
    let python = engines
        .join("TripoSG")
        .join(".venv")
        .join("Scripts")
        .join("python.exe");
    let script = engines.join("prep_image.py");
    if !(python.exists() && script.exists()) {
        return data;
    }
    let dir = std::env::temp_dir().join(format!("hub_rembg_{}", uuid::Uuid::new_v4().simple()));
    let (input, output) = (dir.join("in.png"), dir.join("out.png"));
    let cut = async {
        fs::create_dir_all(&dir).ok()?;
        fs::write(&input, &data).ok()?;
        let mut cmd = util::hidden(&python);
        cmd.arg(&script).arg(&input).arg(&output).kill_on_drop(true);
        let done = tokio::time::timeout(Duration::from_secs(300), cmd.output())
            .await
            .ok()?
            .ok()?;
        done.status
            .success()
            .then(|| fs::read(&output).ok())
            .flatten()
    }
    .await;
    let _ = fs::remove_dir_all(&dir);
    cut.unwrap_or(data)
}

pub(crate) async fn upload(app: &Shared, body: &Value) -> Value {
    let fail = |e: String| json!({"ok": false, "error": e});
    let Some(raw) = body["data"].as_str() else {
        return fail("'data'".into());
    };
    let Some(mut data) = decode_base64(raw) else {
        return fail("Incorrect padding".into());
    };
    if truthy(&body["rembg"]) {
        data = rembg(app, data).await;
    }
    let original = body["name"].as_str().unwrap_or("x.png");
    let ext = util::splitext(util::basename(original)).1.to_lowercase();
    let name = format!(
        "studio_{}{ext}",
        &uuid::Uuid::new_v4().simple().to_string()[..8]
    );
    let part = reqwest::multipart::Part::bytes(data)
        .file_name(name)
        .mime_str("application/octet-stream");
    let part = match part {
        Ok(p) => p,
        Err(e) => return fail(e.to_string()),
    };
    let sent = app
        .http
        .post(format!("{}/upload/image", app.base.comfy_url))
        .timeout(Duration::from_secs(30))
        .multipart(reqwest::multipart::Form::new().part("image", part))
        .send()
        .await
        .and_then(|r| r.error_for_status());
    match sent {
        Ok(r) => match r.json::<Value>().await {
            Ok(v) if v["name"].is_string() => json!({"ok": true, "name": v["name"]}),
            Ok(_) => fail("'name'".into()),
            Err(e) => fail(e.to_string()),
        },
        Err(e) => fail(e.to_string()),
    }
}
