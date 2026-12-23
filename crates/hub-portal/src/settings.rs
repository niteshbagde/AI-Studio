//! The Settings tab: the paths a user may change, checked before they are saved.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::config::{is_comfy_dir, local_port};
use crate::util::{self, text};
use crate::{Portal, PortalConfig};

const KEYS: [&str; 8] = [
    "comfy_dir",
    "model_dirs",
    "llama_server_path",
    "lmstudio_path",
    "ace_url",
    "ace_dir",
    "workspace",
    "outputs_dir",
];

/// The values in use, whether saved or detected.
pub(crate) fn get(app: &Portal) -> Value {
    let cfg = app.cfg();
    let show = |p: &Path| p.to_string_lossy().into_owned();
    let found = |p: &Path| if p.is_file() { show(p) } else { String::new() };
    json!({"ok": true, "first_run": !cfg.settings_file().exists(), "data_dir": cfg.root,
    "values": {
        "comfy_dir": show(&cfg.comfy_dir),
        "model_dirs": cfg.model_dirs,
        "llama_server_path": found(&cfg.llama_server),
        "lmstudio_path": show(&cfg.lms_exe),
        "ace_url": cfg.ace_url,
        "ace_dir": cfg.ace_dir.as_deref().map(show).unwrap_or_default(),
        "workspace": show(&cfg.workspace),
        "outputs_dir": show(&cfg.outputs()),
    }})
}

/// Characters `cmd` would act on: these two folders are passed to it when ComfyUI starts.
fn cmd_safe(path: &str) -> Result<(), String> {
    if path.contains(['&', '|', '<', '>', '^', '%', '"']) {
        return Err("the path must not contain & | < > ^ % or quotes".into());
    }
    Ok(())
}

fn folder(value: &str) -> Result<PathBuf, String> {
    let dir = PathBuf::from(value);
    if !dir.is_absolute() || !dir.is_dir() {
        return Err("enter the full path of an existing folder".into());
    }
    Ok(dir)
}

fn program(value: &str, name: &str) -> Result<(), String> {
    let file = Path::new(value);
    let named = file
        .file_stem()
        .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(name));
    if !file.is_absolute() || !file.is_file() || !named {
        return Err(format!("choose the {name} program file"));
    }
    Ok(())
}

/// The gallery sorts loose media in the outputs folder into sub-folders, so a folder that already
/// holds someone's pictures must not become it.
fn outputs_folder(value: &str, current: &Path) -> Result<(), String> {
    cmd_safe(value)?;
    let dir = Path::new(value);
    if !dir.is_absolute() || dir.parent().is_none() {
        return Err("enter the full path of a folder, not a whole drive".into());
    }
    if dir != current {
        let loose = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| e.path().is_file() && crate::gallery::is_media(&e.file_name().to_string_lossy()));
        if loose {
            return Err("that folder already holds pictures or other media; choose an empty or new folder".into());
        }
    }
    fs::create_dir_all(dir).map_err(|e| format!("cannot create the folder: {e}"))
}

fn check(cfg: &PortalConfig, key: &str, value: &Value) -> Result<Option<Value>, String> {
    if key == "model_dirs" {
        let list = value.as_array().ok_or("expected a list of folders")?;
        let mut dirs = Vec::new();
        for item in list {
            let item = item.as_str().ok_or("expected a list of folders")?.trim();
            if !item.is_empty() {
                folder(item).map_err(|e| format!("{item}: {e}"))?;
                dirs.push(json!(item));
            }
        }
        return Ok((!dirs.is_empty()).then_some(Value::Array(dirs)));
    }
    let value = value.as_str().ok_or("expected text")?.trim();
    if value.is_empty() {
        return Ok(None);
    }
    match key {
        "comfy_dir" => {
            cmd_safe(value)?;
            if !is_comfy_dir(&folder(value)?) {
                return Err("this folder has no ComfyUI in it".into());
            }
        }
        "llama_server_path" => program(value, "llama-server")?,
        "lmstudio_path" => program(value, "LM Studio")?,
        "ace_url" => {
            local_port(value).ok_or("use an address like http://127.0.0.1:8001")?;
        }
        "outputs_dir" => outputs_folder(value, &cfg.outputs())?,
        _ => drop(folder(value)?),
    }
    Ok(Some(json!(value)))
}

/// Merges `changes` into settings.json. An empty value goes back to the automatic one.
pub(crate) fn write(cfg: &PortalConfig, changes: &[(String, Option<Value>)]) -> Result<(), String> {
    let file = cfg.settings_file();
    let mut saved: Map<String, Value> = match fs::read_to_string(&file) {
        // Never overwrite a file the user wrote but that does not parse.
        Ok(s) => serde_json::from_str(s.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("settings.json is not valid JSON: {e}"))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(e) => return Err(e.to_string()),
    };
    for (key, value) in changes {
        match value {
            Some(v) => saved.insert(key.clone(), v.clone()),
            None => saved.shift_remove(key),
        };
    }
    let body = serde_json::to_vec_pretty(&saved).map_err(|e| e.to_string())?;
    fs::create_dir_all(&cfg.root)
        .and_then(|()| util::write_atomic(&file, &body))
        .map_err(|e| e.to_string())
}

/// Saves nothing unless every value is good.
pub(crate) fn save(app: &Portal, body: &Value) -> Value {
    let cfg = app.cfg();
    let mut changes = Vec::new();
    let mut errors = Map::new();
    for (key, value) in body.as_object().into_iter().flatten() {
        let checked = if KEYS.contains(&key.as_str()) {
            check(&cfg, key, value)
        } else {
            Err("unknown setting".into())
        };
        match checked {
            Ok(v) => changes.push((key.clone(), v)),
            Err(e) => {
                errors.insert(key.clone(), json!(e));
            }
        }
    }
    if !errors.is_empty() {
        return json!({"ok": false, "errors": errors, "error": "Please correct the marked settings."});
    }
    match write(&cfg, &changes) {
        Ok(()) => get(app),
        Err(e) => json!({"ok": false, "errors": {}, "error": text(&json!(e))}),
    }
}
