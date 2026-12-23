//! manager_api.py and the rest of server.py: status, models, catalog, downloads, app launch.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Map, Value};
use walkdir::WalkDir;

use crate::util::{self, port_open, round_to, text};
use crate::{lock, AppSpec, Portal, PortalConfig, Shared};

pub(crate) const FOLDERS: [&str; 9] = [
    "unet",
    "text_encoders",
    "vae",
    "checkpoints",
    "loras",
    "controlnet",
    "upscale_models",
    "diffusion_models",
    "lmstudio",
];

pub(crate) struct Download {
    dest: PathBuf,
    name: String,
    folder: String,
    total: u64,
    state: &'static str,
}

pub(crate) fn folder(cfg: &PortalConfig, key: &str) -> Option<PathBuf> {
    if !FOLDERS.contains(&key) {
        return None;
    }
    if key == "lmstudio" {
        return Some(cfg.lms_dir.clone());
    }
    let models = cfg.comfy_models();
    (!models.as_os_str().is_empty()).then(|| models.join(key))
}

pub(crate) fn opened(path: &Path) -> Value {
    match util::open_folder(path) {
        Ok(()) => json!({"ok": true}),
        Err(e) => json!({"ok": false, "error": e}),
    }
}

pub(crate) async fn gpu() -> String {
    #[cfg(windows)]
    {
        let mut cmd = util::hidden("nvidia-smi");
        cmd.args([
            "--query-gpu=name,memory.used,memory.total,temperature.gpu",
            "--format=csv,noheader",
        ])
        .kill_on_drop(true);
        if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(5), cmd.output()).await {
            if out.status.success() {
                return String::from_utf8_lossy(&out.stdout).trim().to_string();
            }
        }
    }
    "n/a".to_string()
}

pub(crate) async fn status(app: &Shared) -> Value {
    let cfg = app.cfg();
    let mut apps = Map::new();
    for spec in &cfg.apps {
        let running = match spec.port {
            Some(p) => json!(port_open(p).await),
            None => Value::Null,
        };
        apps.insert(
            spec.key.clone(),
            json!({"name": spec.name, "url": spec.url, "running": running}),
        );
    }
    let mut system = Map::new();
    system.insert("gpu".into(), json!(gpu().await));
    system.insert("ram_free_gb".into(), Value::Null);
    for (letter, path) in &cfg.disks {
        if let Ok(free) = fs2::available_space(path) {
            system.insert(
                format!("disk_{letter}"),
                json!(round_to(free as f64 / 1e9, 1)),
            );
        }
    }
    json!({"apps": apps, "system": system})
}

pub(crate) fn list_models(app: &Portal) -> Value {
    let scan = |base: PathBuf, exts: &[&str]| -> Vec<Value> {
        WalkDir::new(&base)
            .into_iter()
            .flatten()
            .filter(|e| {
                let name = e.file_name().to_string_lossy().to_lowercase();
                !e.file_type().is_dir() && exts.iter().any(|x| name.ends_with(x))
            })
            .filter_map(|e| {
                let size = fs::metadata(e.path()).ok()?.len();
                let file = e
                    .path()
                    .strip_prefix(&base)
                    .ok()?
                    .to_string_lossy()
                    .into_owned();
                Some(json!({"file": file, "gb": round_to(size as f64 / 1e9, 2)}))
            })
            .collect()
    };
    let cfg = app.cfg();
    json!({
        "lmstudio": scan(cfg.lms_dir.clone(), &[".gguf"]),
        "comfyui": scan(cfg.comfy_models(), &[".gguf", ".safetensors", ".ckpt", ".pth"]),
    })
}

pub(crate) fn checkpoints(app: &Portal) -> Value {
    let dir = app.base.root.join("ai_memory").join("checkpoints");
    let mut files: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().collect();
    files.sort_by_key(|e| e.file_name());
    files
        .iter()
        .filter_map(|e| {
            let body = fs::read(e.path()).ok()?;
            let body = String::from_utf8_lossy(&body).replace("\r\n", "\n");
            Some(json!({"file": e.file_name().to_string_lossy(), "text": body}))
        })
        .collect()
}

/// Where a URL downloads to. `None` for an unknown folder or a name that would leave it.
fn dest_for(cfg: &PortalConfig, url: &str, key: &str) -> Option<(PathBuf, String)> {
    let mut base = folder(cfg, key)?;
    let name = util::unquote(url.split('?').next()?.rsplit('/').next()?);
    if !util::is_plain_name(&name) {
        return None;
    }
    if key == "lmstudio" {
        if let Some((_, rest)) = url.split_once("huggingface.co/") {
            let parts: Vec<&str> = rest.split('/').collect();
            if parts.len() > 2 && !parts[0].is_empty() && !parts[1].is_empty() {
                if !util::is_plain_name(parts[0]) || !util::is_plain_name(parts[1]) {
                    return None;
                }
                base = base.join(parts[0]).join(parts[1]);
            }
        }
    }
    Some((base, name))
}

/// Size announced by a HEAD request, following redirects. 0 if unknown.
async fn remote_size(url: &str) -> u64 {
    let mut cmd = util::hidden("curl");
    cmd.args(["-sIL", "--max-time", "10", "--", url])
        .kill_on_drop(true);
    let Ok(out) = cmd.output().await else {
        return 0;
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.split_once(':'))
        .filter(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .filter_map(|(_, v)| v.trim().parse().ok())
        .next_back()
        .unwrap_or(0)
}

pub(crate) async fn start_download(app: &Shared, body: &Value) -> Value {
    let url = text(&body["url"]).to_string();
    let key = body["folder"]
        .as_str()
        .unwrap_or(if body["folder"].is_null() { "unet" } else { "" });
    let invalid = json!({"ok": false, "error": "need https URL and a valid folder"});
    let cfg = app.cfg();
    if key != "lmstudio" && FOLDERS.contains(&key) && cfg.comfy_models().as_os_str().is_empty() {
        return json!({"ok": false, "error": "Set the ComfyUI folder in Settings first."});
    }
    let Some((base, name)) = dest_for(&cfg, &url, key).filter(|_| url.starts_with("https://"))
    else {
        return invalid;
    };
    if let Err(e) = fs::create_dir_all(&base) {
        return json!({"ok": false, "error": e.to_string()});
    }
    let dest = base.join(&name);
    {
        let mut all = lock(&app.downloads);
        let entry = Download {
            dest: dest.clone(),
            name,
            folder: key.to_string(),
            total: 0,
            state: "running",
        };
        match all.iter_mut().find(|d| d.dest == dest) {
            Some(d) if d.state == "running" => {
                return json!({"ok": true, "note": "already downloading"})
            }
            Some(d) => *d = entry,
            None => all.push(entry),
        }
    }
    let total = remote_size(&url).await;
    let set = move |app: &Portal, dest: &Path, change: &dyn Fn(&mut Download)| {
        if let Some(d) = lock(&app.downloads).iter_mut().find(|d| d.dest == dest) {
            change(d);
        }
    };
    set(app, &dest, &|d| d.total = total);
    let (app, target) = (app.clone(), dest.clone());
    tokio::spawn(async move {
        let mut cmd = util::hidden("curl");
        cmd.args(["-L", "-C", "-", "-s", "-o"])
            .arg(&target)
            .arg("--")
            .arg(&url);
        let ok = cmd.status().await.is_ok_and(|s| s.success());
        set(&app, &target, &|d| {
            d.state = if ok { "done" } else { "failed" }
        });
    });
    json!({"ok": true, "note": "started", "dest": dest.to_string_lossy()})
}

pub(crate) fn download_status(app: &Portal) -> Value {
    lock(&app.downloads)
        .iter()
        .map(|d| {
            let size = fs::metadata(&d.dest).map(|m| m.len()).unwrap_or(0);
            json!({"name": d.name, "folder": d.folder, "total": d.total, "state": d.state,
                   "gb": round_to(size as f64 / 1e9, 2), "total_gb": round_to(d.total as f64 / 1e9, 2)})
        })
        .collect()
}

pub(crate) fn catalog(app: &Portal) -> Value {
    let cfg = app.cfg();
    let raw = cfg.read_asset("models_catalog.json").unwrap_or_default();
    let mut items: Vec<Value> = serde_json::from_str(&raw).unwrap_or_default();
    for item in &mut items {
        let found =
            dest_for(&cfg, text(&item["url"]), text(&item["folder"])).map(|(b, n)| b.join(n));
        let size = found
            .as_ref()
            .and_then(|f| fs::metadata(f).ok())
            .map(|m| m.len())
            .unwrap_or(0);
        let running = lock(&app.downloads)
            .iter()
            .any(|d| Some(&d.dest) == found.as_ref() && d.state == "running");
        let need = item["gb"].as_f64().unwrap_or(0.0) * 1024f64.powi(3) * 0.97; // catalog gb is GiB
        let installed = size > 0 && !running && size as f64 >= need;
        if let Some(o) = item.as_object_mut() {
            o.insert("installed".into(), json!(installed));
            o.insert("partial".into(), json!(size > 0 && !installed));
        }
    }
    Value::Array(items)
}

/// How to start an app that has no fixed command: from the folders in Settings.
fn configured(cfg: &PortalConfig, spec: &AppSpec) -> Result<AppSpec, String> {
    let mut spec = spec.clone();
    if !spec.cmd.is_empty() {
        return Ok(spec);
    }
    match spec.key.as_str() {
        "comfyui" => {
            spec.cmd = comfy_command(cfg)
                .ok_or("ComfyUI was not found. Set its folder in Settings.")?;
            spec.cwd = Some(cfg.comfy_dir.clone());
            spec.new_console = true;
        }
        "lmstudio" if cfg.lms_exe.is_file() => {
            spec.cmd = vec![cfg.lms_exe.to_string_lossy().into_owned()];
        }
        "lmstudio" => return Err("LM Studio was not found. Set its program in Settings.".into()),
        _ => return Err("nothing to start".into()),
    }
    Ok(spec)
}

/// Runs ComfyUI's Python directly where possible, so results go straight to the outputs folder.
fn comfy_command(cfg: &PortalConfig) -> Option<Vec<String>> {
    let dir = &cfg.comfy_dir;
    if dir.as_os_str().is_empty() {
        return None;
    }
    let show = |p: PathBuf| p.to_string_lossy().into_owned();
    let output = ["--output-directory".to_string(), show(cfg.outputs())];
    let embedded = dir.join("python_embeded").join("python.exe");
    let nested = dir.join("ComfyUI").join("main.py");
    let cmd = if embedded.is_file() && nested.is_file() {
        vec![
            show(embedded),
            "-s".into(),
            show(nested),
            "--windows-standalone-build".into(),
        ]
    } else if let Some(main) = [dir.join("main.py"), nested].into_iter().find(|p| p.is_file()) {
        let python = [".venv", "venv"]
            .iter()
            .map(|v| dir.join(v).join("Scripts").join("python.exe"))
            .find(|p| p.is_file())
            .map_or_else(|| "python".to_string(), show);
        vec![python, show(main)]
    } else {
        let bat = ["run_nvidia_gpu.bat", "run_cpu.bat"]
            .iter()
            .find(|b| dir.join(b).is_file())?;
        return Some(vec!["cmd".into(), "/c".into(), bat.to_string()]);
    };
    Some(cmd.into_iter().chain(output).collect())
}

fn start_app(spec: &AppSpec) -> std::io::Result<()> {
    let (program, args) = spec
        .cmd
        .split_first()
        .ok_or_else(|| std::io::Error::other("nothing to start"))?;
    #[cfg(windows)]
    let mut cmd = if spec.new_console {
        // `start` gives the child a console with working handles even when we have none.
        let mut c = util::hidden("cmd");
        c.args(["/c", "start", ""]).arg(program).args(args);
        c
    } else {
        let mut c = tokio::process::Command::new(program);
        c.args(args);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = tokio::process::Command::new(program);
        c.args(args);
        c
    };
    if let Some(dir) = &spec.cwd {
        cmd.current_dir(dir);
    }
    cmd.spawn().map(drop)
}

pub(crate) async fn launch(app: &Shared, key: &str) -> (StatusCode, Value) {
    let cfg = app.cfg();
    let Some(spec) = cfg.apps.iter().find(|a| a.key == key) else {
        return (
            StatusCode::NOT_FOUND,
            json!({"ok": false, "error": "unknown app"}),
        );
    };
    let running = match spec.port {
        Some(p) => port_open(p).await,
        None => false,
    };
    if !running {
        let started = configured(&cfg, spec)
            .and_then(|spec| start_app(&spec).map_err(|e| e.to_string()));
        if let Err(e) = started {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({"ok": false, "error": e}),
            );
        }
    }
    after_launch(app, key, spec.port);
    (
        StatusCode::OK,
        json!({"ok": true, "note": if running { "already running" } else { "starting" }}),
    )
}

fn set_phase(app: &Portal, key: &str, phase: &str, msg: impl Into<String>) {
    lock(&app.launch).insert(key.to_string(), json!({"phase": phase, "msg": msg.into()}));
}

/// Watch a launched app and warm up its models.
fn after_launch(app: &Shared, key: &str, port: Option<u16>) {
    {
        let mut all = lock(&app.launch);
        let phase = all
            .get(key)
            .map(|v| text(&v["phase"]).to_string())
            .unwrap_or_default();
        if ["starting", "warming", "loading"].contains(&phase.as_str()) {
            return;
        }
        all.insert(
            key.to_string(),
            json!({"phase": "starting", "msg": "Starting, please wait..."}),
        );
    }
    let (app, key) = (app.clone(), key.to_string());
    tokio::spawn(async move {
        if let Some(port) = port {
            let mut up = false;
            for _ in 0..240 {
                up = port_open(port).await;
                if up {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            if !up {
                return set_phase(&app, &key, "failed", "App did not open its port in 4 min");
            }
        }
        let raw = app.base.read_asset("launch_config.json").unwrap_or_default();
        let all: Value = serde_json::from_str(&raw).unwrap_or_default();
        let cfg = all[key.as_str()].clone();
        match key.as_str() {
            "comfyui" => warm_comfy(&app, &key, &cfg).await,
            "lmstudio" => load_lmstudio(&app, &key, &cfg).await,
            _ => set_phase(&app, &key, "done", "Launched"),
        }
    });
}

/// Read the model files once so they are in the OS cache for the first run.
async fn warm_comfy(app: &Shared, key: &str, cfg: &Value) {
    set_phase(app, key, "ready", "ComfyUI is up");
    let models = app.cfg().comfy_models();
    let files: Vec<PathBuf> = cfg["warm"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|f| models.join(f))
        .filter(|f| f.exists())
        .collect();
    let total = files.len();
    for (i, file) in files.into_iter().enumerate() {
        let name = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        set_phase(
            app,
            key,
            "warming",
            format!("Getting {name} ready ({} of {total})", i + 1),
        );
        let read = tokio::task::spawn_blocking(move || -> std::io::Result<()> {
            let mut file = fs::File::open(file)?;
            let mut buf = vec![0; 32 * 1024 * 1024];
            while file.read(&mut buf)? > 0 {}
            Ok(())
        })
        .await;
        match read {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return set_phase(app, key, "failed", e.to_string()),
            Err(e) => return set_phase(app, key, "failed", e.to_string()),
        }
    }
    set_phase(
        app,
        key,
        "done",
        "ComfyUI is ready. Your models are loaded into memory.",
    );
}

async fn load_lmstudio(app: &Shared, key: &str, cfg: &Value) {
    let lms = &app.base.lms_cli;
    if !lms.exists() {
        return set_phase(
            app,
            key,
            "done",
            "LM Studio running (lms CLI not found, load a model manually)",
        );
    }
    let run = |args: Vec<String>, secs: u64| async move {
        let mut cmd = util::hidden(lms);
        cmd.args(args).kill_on_drop(true);
        match tokio::time::timeout(Duration::from_secs(secs), cmd.output()).await {
            Ok(r) => r.map_err(|e| e.to_string()),
            Err(_) => Err(format!("lms timed out after {secs} seconds")),
        }
    };
    set_phase(app, key, "loading", "Starting LM Studio server...");
    if let Err(e) = run(vec!["server".into(), "start".into()], 60).await {
        return set_phase(app, key, "failed", e);
    }
    let name = cfg["load"].as_str().filter(|s| !s.is_empty());
    if let Some(name) = name {
        set_phase(app, key, "loading", format!("Loading {name}..."));
        let option = |k: &str, default: &str| match &cfg[k] {
            Value::Null => default.to_string(),
            Value::String(s) => s.clone(),
            v => v.to_string(),
        };
        let args = vec![
            "load".into(),
            name.into(),
            "-y".into(),
            "--gpu".into(),
            option("gpu", "0.6"),
            "--context-length".into(),
            option("context", "4096"),
        ];
        match run(args, 600).await {
            Ok(out) if out.status.success() => {}
            Ok(out) => {
                let err = if out.stderr.is_empty() {
                    out.stdout
                } else {
                    out.stderr
                };
                let err = String::from_utf8_lossy(&err).trim().to_string();
                let tail: String = err
                    .chars()
                    .skip(err.chars().count().saturating_sub(200))
                    .collect();
                return set_phase(app, key, "failed", tail);
            }
            Err(e) => return set_phase(app, key, "failed", e),
        }
    }
    set_phase(
        app,
        key,
        "done",
        match name {
            Some(name) => format!("LM Studio ready, loaded {name}"),
            None => "LM Studio is ready.".to_string(),
        },
    );
}
