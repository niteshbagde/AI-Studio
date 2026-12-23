//! music_api.py: songs through the ACE-Step 1.5 API server.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

use crate::util::{self, float, port_open, quote, text, truthy};
use crate::{gallery, lock, studio::decode_base64, Portal, Shared};

const AUDIO_EXT: [&str; 7] = [".mp3", ".wav", ".flac", ".ogg", ".opus", ".m4a", ".aac"];
/// A "12 GB" card reports a little less than 12288 MiB.
const BIG_MIB: u32 = 11_500;
const TURBO: &str = "acestep-v15-turbo";

struct Model {
    id: &'static str,
    name: &'static str,
    steps: i64,
    max_steps: i64,
    cfg: bool,
    /// Fits a small graphics card; the others need `BIG_MIB`.
    fits: bool,
    note: &'static str,
}

#[rustfmt::skip]
const MODELS: [Model; 5] = [
    Model { id: TURBO, name: "Turbo (fast, recommended)", steps: 8, max_steps: 8, cfg: false, fits: true,
        note: "Fast, good quality. Best for trying ideas. Makes a 1 minute song in about 30 seconds." },
    Model { id: "acestep-v15-sft", name: "SFT (cleaner sound, slower)", steps: 32, max_steps: 60, cfg: true, fits: true,
        note: "Higher audio quality and follows your words more closely, but takes several times longer." },
    Model { id: "acestep-v15-base", name: "Base (most variety)", steps: 32, max_steps: 60, cfg: true, fits: true,
        note: "Most creative variety. Slower." },
    Model { id: "acestep-v15-xl-turbo", name: "XL Turbo (best, needs big card)", steps: 8, max_steps: 8, cfg: false, fits: false,
        note: "4B model. Needs about 12 GB of graphics memory or more." },
    Model { id: "acestep-v15-xl-sft", name: "XL SFT (top quality, needs big card)", steps: 32, max_steps: 60, cfg: true, fits: false,
        note: "Highest quality. Needs 12 GB of graphics memory or more." },
];

#[derive(Clone)]
struct Job {
    info: Value,
    files: Option<Value>,
    started: Instant,
    title: String,
}

pub(crate) struct Music {
    model: String,
    switch: Value,
    jobs: HashMap<String, Job>,
}

impl Default for Music {
    fn default() -> Self {
        Self {
            model: TURBO.into(),
            switch: json!({"state": "idle"}),
            jobs: HashMap::new(),
        }
    }
}

fn python(app: &Portal) -> PathBuf {
    app.cfg().engine_dir()
        .join(".venv")
        .join("Scripts")
        .join("python.exe")
}

fn downloaded(app: &Portal, id: &str) -> bool {
    app.cfg().engine_dir().join("checkpoints").join(id).is_dir()
}

fn switching(app: &Portal) -> bool {
    lock(&app.music).switch["state"] == "working"
}

pub(crate) async fn status(app: &Shared) -> Value {
    let running = port_open(app.cfg().ace_port).await;
    let mut busy = Vec::new();
    for (name, port) in [
        ("ComfyUI", app.cfg().comfy_port),
        ("LM Studio", app.cfg().lms_port),
    ] {
        if port_open(port).await {
            busy.push(name);
        }
    }
    let m = lock(&app.music);
    json!({"installed": python(app).is_file(), "running": running, "model": m.model,
           "switch": m.switch, "busy_apps": busy})
}

pub(crate) async fn start(app: &Shared) -> Value {
    if port_open(app.cfg().ace_port).await {
        return json!({"ok": true, "note": "already running"});
    }
    if !python(app).is_file() {
        return json!({"ok": false, "error": "The music engine is not installed yet. Run the install step first."});
    }
    let spawn = || -> std::io::Result<()> {
        let path = app.base.root.join("acestep_api.log");
        let log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        let port = app.cfg().ace_port.to_string();
        util::hidden(python(app))
            .args(["-m", "acestep.api_server"])
            .current_dir(app.cfg().engine_dir())
            .envs([
                ("ACESTEP_API_HOST", "127.0.0.1"),
                ("ACESTEP_API_PORT", port.as_str()),
                ("ACESTEP_INIT_LLM", "false"), // no language model: fits small graphics cards
                ("ACESTEP_OFFLOAD_TO_CPU", "true"),
                ("ACESTEP_OFFLOAD_DIT_TO_CPU", "true"),
                ("ACESTEP_DTYPE", "bfloat16"), // float16 overflows (NaN) on some cards
                ("ACESTEP_USE_FLASH_ATTENTION", "false"),
                ("PYTHONUTF8", "1"),
            ])
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log))
            .spawn()
            .map(drop)
    };
    match spawn() {
        Ok(()) => {
            let mut m = lock(&app.music);
            m.model = TURBO.into();
            m.switch = json!({"state": "idle"});
            json!({"ok": true, "note": "starting"})
        }
        Err(e) => json!({"ok": false, "error": e.to_string()}),
    }
}

pub(crate) async fn stop(app: &Shared) -> Value {
    #[cfg(windows)]
    {
        let script = format!(
            "Get-NetTCPConnection -LocalPort {} -State Listen -ErrorAction SilentlyContinue | \
             ForEach-Object {{ Stop-Process -Id $_.OwningProcess -Force }}",
            app.cfg().ace_port
        );
        let mut cmd = util::hidden("powershell");
        cmd.args(["-NoProfile", "-Command", &script])
            .kill_on_drop(true);
        match tokio::time::timeout(Duration::from_secs(20), cmd.status()).await {
            Ok(Ok(_)) => json!({"ok": true}),
            Ok(Err(e)) => json!({"ok": false, "error": e.to_string()}),
            Err(_) => json!({"ok": false, "error": "powershell timed out"}),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        json!({"ok": false, "error": "Stopping the engine is only supported on Windows."})
    }
}

/// Total graphics memory from `name, used, total, temperature`.
fn vram_mib(gpu: &str) -> Option<u32> {
    let total = gpu.lines().next()?.split(',').nth(2)?;
    total.split_whitespace().next()?.parse().ok()
}

async fn big_card() -> bool {
    vram_mib(&crate::manager::gpu().await).is_some_and(|m| m >= BIG_MIB)
}

pub(crate) async fn models(app: &Portal) -> Value {
    let big = big_card().await;
    let m = lock(&app.music);
    let list: Vec<Value> = MODELS
        .iter()
        .map(|x| {
            json!({"id": x.id, "name": x.name, "steps": x.steps, "max_steps": x.max_steps, "cfg": x.cfg,
                   "fits": x.fits || big, "note": x.note, "downloaded": downloaded(app, x.id), "current": x.id == m.model})
        })
        .collect();
    json!({"ok": true, "models": list, "current": m.model, "switch": m.switch})
}

pub(crate) async fn switch_model(app: &Shared, body: &Value) -> Value {
    let id = text(&body["model"]).trim().to_string();
    let Some(model) = MODELS.iter().find(|x| x.id == id) else {
        return json!({"ok": false, "error": "Unknown model."});
    };
    if !port_open(app.cfg().ace_port).await {
        return json!({"ok": false, "error": "Start the music engine first."});
    }
    let fits = model.fits || big_card().await;
    {
        let mut m = lock(&app.music);
        if m.switch["state"] == "working" {
            return json!({"ok": false, "error": "A model is already loading. Please wait."});
        }
        if !fits {
            return json!({"ok": false, "error": "This model needs about 12 GB of graphics memory, more than was detected on this computer."});
        }
        m.switch = json!({"state": "working", "model": id, "downloaded": downloaded(app, &id)});
    }
    let app = app.clone();
    tokio::spawn(async move {
        let sent = app
            .http
            .post(format!("{}/v1/init", app.cfg().ace_url))
            .timeout(Duration::from_secs(3600))
            .json(&json!({"model": id}))
            .send()
            .await;
        let result = match sent {
            Ok(r) if r.status().is_success() => {
                r.json::<Value>().await.map(drop).map_err(|e| e.to_string())
            }
            Ok(r) => {
                let status = r.status();
                let body: Value = r.json().await.unwrap_or_default();
                Err(body["error"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .unwrap_or(status.to_string()))
            }
            Err(e) => Err(e.to_string()),
        };
        let mut m = lock(&app.music);
        match result {
            Ok(()) => {
                m.model = id.clone();
                m.switch = json!({"state": "done", "model": id});
            }
            Err(e) => {
                let error = format!("The engine could not load this model: {e}");
                m.switch = json!({"state": "failed", "model": id, "error": error});
            }
        }
    });
    json!({"ok": true, "note": "loading"})
}

fn safe_name(name: &str) -> String {
    let base = util::basename(if name.is_empty() { "audio" } else { name });
    let (stem, ext) = util::splitext(base);
    let mut clean = String::new();
    let mut replaced = false;
    for c in stem.chars() {
        if c.is_ascii_alphanumeric() || "._ -".contains(c) {
            clean.push(c);
            replaced = false;
        } else if !replaced {
            clean.push('_');
            replaced = true;
        }
    }
    let clean = clean.trim_matches([' ', '.']);
    let stem: String = if clean.is_empty() { "audio" } else { clean }
        .chars()
        .take(60)
        .collect();
    let ext = ext.to_lowercase();
    stem + if AUDIO_EXT.contains(&ext.as_str()) {
        &ext
    } else {
        ".wav"
    }
}

pub(crate) fn upload(app: &Portal, body: &Value) -> Value {
    let fail = |e: &str| json!({"ok": false, "error": e});
    let Some(raw) = decode_base64(text(&body["data"])) else {
        return fail("The file could not be read.");
    };
    if raw.is_empty() {
        return fail("The file is empty.");
    }
    if raw.len() > 60 * 1024 * 1024 {
        return fail("The file is too big. Use one under 60 MB.");
    }
    let name = format!(
        "{}_{}",
        chrono::Local::now().format("%m%d_%H%M%S"),
        safe_name(text(&body["name"]))
    );
    let dir = app.cfg().refs_dir();
    if let Err(e) =
        fs::create_dir_all(&dir).and_then(|()| util::write_atomic(&dir.join(&name), &raw))
    {
        return fail(&e.to_string());
    }
    json!({"ok": true, "ref": format!("ref:{name}"), "url": format!("/api/music/ref/{}", quote(&name)), "name": name})
}

pub(crate) fn refs(app: &Portal) -> Value {
    let mut names: Vec<String> = fs::read_dir(app.cfg().refs_dir())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| AUDIO_EXT.iter().any(|x| n.to_lowercase().ends_with(x)))
        .collect();
    names.sort_by(|a, b| b.cmp(a));
    let items: Vec<Value> = names
        .iter()
        .take(40)
        .map(|n| json!({"ref": format!("ref:{n}"), "name": n, "url": format!("/api/music/ref/{}", quote(n))}))
        .collect();
    json!({"ok": true, "refs": items})
}

/// `name` is still percent-encoded. Anything with a directory part is rejected.
pub(crate) fn ref_file(app: &Portal, name: &str) -> Option<PathBuf> {
    let name = util::unquote(name);
    let file = app.cfg().refs_dir().join(&name);
    (util::is_plain_name(&name) && file.is_file()).then_some(file)
}

/// 'ref:<file>' (uploaded) or '/media/out/...' (a song made here) -> path.
fn resolve_ref(app: &Portal, r: &str) -> Option<PathBuf> {
    let path = if let Some(name) = r.strip_prefix("ref:") {
        app.cfg().refs_dir().join(util::basename(name))
    } else {
        util::safe_join(
            &app.cfg().outputs(),
            &util::unquote(r.strip_prefix("/media/out/")?),
        )?
    };
    path.is_file().then_some(path)
}

fn clamp_int(v: &Value, lo: i64, hi: i64, default: i64) -> i64 {
    float(v)
        .filter(|f| f.is_finite())
        .map_or(default, |f| (f as i64).clamp(lo, hi))
}

fn clamp(v: &Value, lo: f64, hi: f64, default: f64) -> f64 {
    float(v)
        .filter(|f| !f.is_nan())
        .map_or(default, |f| f.clamp(lo, hi))
}

async fn engine_reply(sent: Result<reqwest::Response, reqwest::Error>) -> Result<Value, String> {
    let res = sent.map_err(|e| e.to_string())?;
    let status = res.status();
    if !status.is_success() {
        let body: Value = res.json().await.unwrap_or_default();
        return Err(body["detail"]
            .as_str()
            .map(String::from)
            .unwrap_or(format!("HTTP Error {status}")));
    }
    res.json().await.map_err(|e| e.to_string())
}

/// JSON, or a form upload when there is audio (the engine refuses absolute file paths).
async fn release_task(
    app: &Portal,
    payload: &Map<String, Value>,
    file: Option<(&str, &Path)>,
) -> Result<String, String> {
    let url = format!("{}/release_task", app.cfg().ace_url);
    let request = match file {
        None => app
            .http
            .post(url)
            .timeout(Duration::from_secs(20))
            .json(payload),
        Some((field, path)) => {
            let mut form = reqwest::multipart::Form::new();
            for (k, v) in payload {
                let v = v
                    .as_str()
                    .map(String::from)
                    .unwrap_or_else(|| v.to_string());
                form = form.text(k.clone(), v);
            }
            let data = tokio::fs::read(path).await.map_err(|e| e.to_string())?;
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let part = reqwest::multipart::Part::bytes(data).file_name(name);
            app.http
                .post(url)
                .timeout(Duration::from_secs(60))
                .multipart(form.part(field.to_string(), part))
        }
    };
    let reply = engine_reply(request.send().await).await?;
    reply["data"]["task_id"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| "'task_id'".to_string())
}

pub(crate) async fn generate(app: &Shared, body: &Value) -> Value {
    let fail = |e: String| json!({"ok": false, "error": e});
    if !port_open(app.cfg().ace_port).await {
        return fail("The music engine is not running. Press Start music engine first.".into());
    }
    if switching(app) {
        return fail("A model is still loading. Please wait a moment.".into());
    }
    let prompt = text(&body["prompt"]).trim().to_string();
    let mode = body["mode"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("create")
        .to_string();
    if prompt.is_empty() && (mode == "create" || mode == "style") {
        return fail("Please describe the style of music you want.".into());
    }
    let instrumental = truthy(&body["instrumental"]);
    let lyrics = if instrumental {
        "[Instrumental]"
    } else {
        text(&body["lyrics"]).trim()
    }
    .to_string();
    let seed = &body["seed"];
    let random = seed.is_null() || *seed == "" || *seed == -1 || *seed == "-1";
    let current = lock(&app.music).model.clone();
    let model = MODELS
        .iter()
        .find(|x| x.id == current)
        .unwrap_or(&MODELS[0]);
    let language = if truthy(&body["language"]) {
        body["language"].clone()
    } else {
        json!("en")
    };
    let Value::Object(mut payload) = json!({
        "prompt": if prompt.is_empty() { "same song" } else { &prompt }, "lyrics": lyrics,
        "audio_duration": clamp_int(&body["duration"], 10, 240, 60),
        "vocal_language": language, "audio_format": "wav",
        "thinking": false, "use_cot_caption": false, "use_cot_language": false, "use_format": false,
        "inference_steps": clamp_int(&body["steps"], 1, model.max_steps, model.steps),
        "batch_size": clamp_int(&body["count"], 1, 2, 1),
        "use_random_seed": random,
    }) else {
        return fail("internal error".into());
    };
    let mut set = |k: &str, v: Value| {
        payload.insert(k.to_string(), v);
    };
    if model.cfg {
        set(
            "guidance_scale",
            json!(clamp(&body["guidance"], 1.0, 15.0, 7.0)),
        );
    }
    if !random {
        set("seed", json!(clamp_int(seed, 0, i64::from(i32::MAX), 0)));
    }
    if truthy(&body["bpm"]) {
        set("bpm", json!(clamp_int(&body["bpm"], 30, 300, 120)));
    }
    if truthy(&body["key"]) {
        let key = body["key"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| body["key"].to_string());
        set("key_scale", json!(key.chars().take(12).collect::<String>()));
    }
    let source = resolve_ref(app, text(&body["ref"]));
    if ["style", "cover", "repaint"].contains(&mode.as_str()) && source.is_none() {
        return fail("Please add a song first (upload one or pick one from your library).".into());
    }
    let mut field = None;
    match mode.as_str() {
        "style" => field = Some("reference_audio"),
        "cover" => {
            set("task_type", json!("cover"));
            set(
                "audio_cover_strength",
                json!(clamp(&body["strength"], 0.0, 1.0, 0.7)),
            );
            field = Some("src_audio");
        }
        "repaint" => {
            set("task_type", json!("repaint"));
            set(
                "repainting_start",
                json!(clamp(&body["start"], 0.0, 600.0, 0.0)),
            );
            set(
                "repainting_end",
                json!(clamp(&body["end"], -1.0, 600.0, -1.0)),
            );
            set("chunk_mask_mode", json!("explicit"));
            field = Some("src_audio");
        }
        _ => {}
    }
    if field == Some("src_audio") {
        payload.shift_remove("audio_duration"); // follow the length of the source song
    }
    let file = field.zip(source.as_deref());
    let id = match release_task(app, &payload, file).await {
        Ok(id) => id,
        Err(e) => return fail(format!("The music engine did not accept the job: {e}")),
    };
    let label = match mode.as_str() {
        "style" => "[style ref] ",
        "cover" => "[cover] ",
        "repaint" => "[repaint] ",
        _ => "",
    };
    let mut described = format!("{label}{prompt}");
    if !instrumental && !lyrics.is_empty() {
        described += &format!(
            " | lyrics: {}",
            lyrics.chars().take(120).collect::<String>()
        );
    }
    let job = Job {
        info: json!({"prompt": described, "template": "Song (ACE-Step)", "preset": model.id, "seed": null}),
        files: None,
        started: Instant::now(),
        title: text(&body["title"]).trim().chars().take(60).collect(),
    };
    lock(&app.music).jobs.insert(id.clone(), job);
    json!({"ok": true, "job": id})
}

/// Download the finished songs into Outputs/Audio/<date>/.
async fn save(app: &Portal, id: &str, results: &[Value]) -> Result<Value, String> {
    let job = lock(&app.music)
        .jobs
        .get(id)
        .cloned()
        .unwrap_or_else(|| Job {
            info: json!({"prompt": "", "template": "Song (ACE-Step)"}),
            files: None,
            started: Instant::now(),
            title: String::new(),
        });
    let folder = app.cfg().outputs().join("Audio").join(util::today());
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let stamp = chrono::Local::now().format("%H%M%S");
    let title: String = job
        .title
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || " _-".contains(*c))
        .collect();
    let title = title.trim().replace(' ', "_");
    let title = if title.is_empty() { "song" } else { &title };
    let mut urls = Vec::new();
    for (n, result) in results.iter().enumerate() {
        let file = text(&result["file"]);
        let src = if file.starts_with("http") {
            file.to_string()
        } else {
            format!("{}/{}", app.cfg().ace_url, file.trim_start_matches('/'))
        };
        let parsed = url::Url::parse(&src).map_err(|e| e.to_string())?;
        let ext_of = |p: &str| util::splitext(util::basename(p)).1.to_string();
        let mut ext = ext_of(parsed.path());
        if let Some((_, path)) = parsed.query_pairs().find(|(k, _)| k == "path") {
            let from_query = ext_of(&path);
            if !from_query.is_empty() {
                ext = from_query;
            }
        }
        // The extension comes from the engine; keep it a plain suffix.
        if ext.len() < 2 || !ext[1..].chars().all(|c| c.is_ascii_alphanumeric()) {
            ext = ".wav".into();
        }
        let suffix = if results.len() == 1 {
            String::new()
        } else {
            format!("_{}", n + 1)
        };
        let dest = folder.join(format!("{title}_{stamp}{suffix}{ext}"));
        let sent = app
            .http
            .get(parsed)
            .timeout(Duration::from_secs(60))
            .send()
            .await;
        let data = sent
            .and_then(|r| r.error_for_status())
            .map_err(|e| e.to_string())?;
        let data = data.bytes().await.map_err(|e| e.to_string())?;
        util::write_atomic(&dest, &data).map_err(|e| e.to_string())?;
        let rel = gallery::rel_of(app, &dest);
        let mut info = job.info.clone();
        let seed = match &result["seed_value"] {
            Value::String(s) => s.split(',').next().unwrap_or("").to_string(),
            Value::Number(n) if n.as_f64() != Some(0.0) => n.to_string(),
            _ => String::new(),
        };
        info["seed"] = if seed.is_empty() {
            Value::Null
        } else {
            json!(seed)
        };
        gallery::update_meta(app, |m| {
            m.insert(rel.clone(), info);
        });
        let name = dest
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        urls.push(json!({"url": format!("/media/out/{}", quote(&rel)), "name": name}));
    }
    let urls = Value::Array(urls);
    if let Some(j) = lock(&app.music).jobs.get_mut(id) {
        j.files = Some(urls.clone());
    }
    Ok(urls)
}

fn finished(app: &Portal, id: &str) -> Option<Value> {
    let files = lock(&app.music).jobs.get(id)?.files.clone()?;
    Some(json!({"ok": true, "state": "done", "files": files}))
}

pub(crate) async fn job(app: &Shared, id: &str) -> Value {
    if let Some(done) = finished(app, id) {
        return done;
    }
    let sent = app
        .http
        .post(format!("{}/query_result", app.cfg().ace_url))
        .timeout(Duration::from_secs(20))
        .json(&json!({"task_id_list": [id]}))
        .send()
        .await;
    let item = match engine_reply(sent).await {
        Ok(r) => r["data"][0].clone(),
        Err(e) => {
            return json!({"ok": true, "state": "working", "note": format!("waiting for the engine ({e})")})
        }
    };
    if item["status"] == 2 {
        return json!({"ok": false, "state": "failed", "error": "The engine could not make this song. Try a shorter length or another model."});
    }
    if item["status"] != 1 {
        let started = lock(&app.music).jobs.get(id).map(|j| j.started);
        let seconds = started.map_or(0, |s| s.elapsed().as_secs());
        return json!({"ok": true, "state": "working", "seconds": seconds});
    }
    let _guard = app.saving.lock().await;
    if let Some(done) = finished(app, id) {
        return done;
    }
    let raw = item["result"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("[]");
    let saved = match serde_json::from_str::<Vec<Value>>(raw) {
        Ok(results) => save(app, id, &results).await,
        Err(e) => Err(e.to_string()),
    };
    match saved {
        Ok(files) => json!({"ok": true, "state": "done", "files": files}),
        Err(e) => {
            json!({"ok": false, "state": "failed", "error": format!("Could not save the song: {e}")})
        }
    }
}

fn strip_think(mut s: String) -> String {
    while let Some(start) = s.find("<think>") {
        let Some(len) = s[start..].find("</think>") else {
            break;
        };
        s.replace_range(start..start + len + "</think>".len(), "");
    }
    s.trim().to_string()
}

pub(crate) async fn lyrics(app: &Shared, body: &Value) -> Value {
    let fail = |e: String| json!({"ok": false, "error": e});
    let idea = text(&body["idea"]).trim();
    if idea.is_empty() {
        return fail("Write a few words about the song first.".into());
    }
    if !port_open(app.cfg().lms_port).await {
        return fail("The lyric writer uses LM Studio. Open LM Studio, load a chat model and start its server, then try again.".into());
    }
    let language = body["language"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("English");
    let message = format!(
        "Write song lyrics about: {idea}. Language: {language}. Use section tags on their own lines such as [Verse], [Chorus], [Bridge]. \
         Short lines that are easy to sing. Output only the lyrics."
    );
    let sent = app
        .http
        .post(format!("{}/v1/chat/completions", app.cfg().lms_url))
        .timeout(Duration::from_secs(180))
        .json(&json!({"messages": [{"role": "user", "content": message}], "temperature": 0.9, "max_tokens": 700}))
        .send()
        .await;
    match engine_reply(sent).await {
        Ok(r) => match r["choices"][0]["message"]["content"].as_str() {
            Some(t) => json!({"ok": true, "lyrics": strip_think(t.trim().to_string())}),
            None => fail("LM Studio did not answer: 'choices'".into()),
        },
        Err(e) => fail(format!("LM Studio did not answer: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphics_memory_is_read_from_nvidia_smi() {
        assert_eq!(vram_mib("NVIDIA X, 377 MiB, 16376 MiB, 50\nNVIDIA Y, 1 MiB, 2 MiB, 3"), Some(16376));
        for none in ["n/a", "", "name, 1 MiB, [N/A], 40"] {
            assert_eq!(vram_mib(none), None, "{none}");
        }
    }
}
