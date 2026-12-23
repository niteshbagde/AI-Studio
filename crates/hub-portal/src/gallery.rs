//! gallery_api.py: Outputs/<Type>/<date>/<file> plus gallery_meta.json.

use std::fs;
use std::path::Path;

use serde::Serialize;
use serde_json::{json, Map, Value};
use walkdir::WalkDir;

use crate::util::{self, free_name, quote};
use crate::{lock, Portal};

fn kind(name: &str) -> Option<(&'static str, &'static str)> {
    const KINDS: [(&str, &str, &[&str]); 4] = [
        ("video", "Videos", &[".mp4", ".webm", ".mov"]),
        (
            "image",
            "Images",
            &[".png", ".jpg", ".jpeg", ".webp", ".gif"],
        ),
        (
            "3d",
            "3D_Models",
            &[".glb", ".gltf", ".obj", ".ply", ".stl", ".fbx", ".dae"],
        ),
        (
            "audio",
            "Audio",
            &[".mp3", ".wav", ".flac", ".ogg", ".opus", ".aac", ".m4a"],
        ),
    ];
    let n = name.to_lowercase();
    KINDS
        .iter()
        .find(|k| k.2.iter().any(|e| n.ends_with(e)))
        .map(|k| (k.0, k.1))
}

pub(crate) fn is_media(name: &str) -> bool {
    kind(name).is_some()
}

/// `None` if the file exists but cannot be parsed; it must then not be overwritten.
fn read_meta(path: &Path) -> Option<Map<String, Value>> {
    match fs::read_to_string(path) {
        Ok(s) => serde_json::from_str(s.trim_start_matches('\u{feff}')).ok(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Map::new()),
        Err(_) => None,
    }
}

/// Locked, atomic read-modify-write of gallery_meta.json. False if nothing was saved.
pub(crate) fn update_meta(app: &Portal, change: impl FnOnce(&mut Map<String, Value>)) -> bool {
    let _guard = lock(&app.meta_lock);
    let path = app.cfg().meta_file();
    let Some(mut meta) = read_meta(&path) else {
        return false;
    };
    change(&mut meta);
    let mut out = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b" ");
    let mut ser = serde_json::Serializer::with_formatter(&mut out, formatter);
    meta.serialize(&mut ser).is_ok() && util::write_atomic(&path, &out).is_ok()
}

fn rel(out: &Path, file: &Path) -> String {
    file.strip_prefix(out)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/")
}

pub(crate) fn rel_of(app: &Portal, file: &Path) -> String {
    rel(&app.cfg().outputs(), file)
}

/// Move loose files from the Outputs root into <Type>/<date>/. Returns old name -> new relative path.
fn organize(app: &Portal) -> Map<String, Value> {
    let out = app.cfg().outputs();
    let mut moved = Map::new();
    for entry in fs::read_dir(&out).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let file = entry.path();
        let (Some((_, folder)), true) = (kind(&name), file.is_file()) else {
            continue;
        };
        let Ok(modified) = fs::metadata(&file).and_then(|m| m.modified()) else {
            continue;
        };
        let when = util::local(modified);
        let dir = out.join(folder).join(when.format("%Y-%m-%d").to_string());
        if fs::create_dir_all(&dir).is_err() {
            continue;
        }
        let (mut base, ext) = util::splitext(&name);
        let renamed;
        if base.starts_with("meshsave_") {
            renamed = format!("model_{}", when.format("%H%M%S"));
            base = &renamed;
        }
        let dest = free_name(&dir, base, ext);
        // Fails while the file is still being written; it is tidied next time.
        if fs::rename(&file, &dest).is_ok() {
            moved.insert(name.clone(), json!(rel(&out, &dest)));
        }
    }
    moved
}

/// Called when a job is done: tidy files, remember the description, return same-origin URLs.
pub(crate) fn finalize(app: &Portal, pid: &str, outputs: &Value) -> Vec<String> {
    if let Some(urls) = lock(&app.finished).get(pid).filter(|u| !u.is_empty()) {
        return urls.clone();
    }
    let moved = organize(app);
    let mut rels = Vec::new();
    for node in outputs.as_object().into_iter().flat_map(|o| o.values()) {
        for list in node.as_object().into_iter().flat_map(|o| o.values()) {
            for f in list.as_array().into_iter().flatten() {
                let Some(name) = f.get("filename").and_then(Value::as_str) else {
                    continue;
                };
                let sub = util::text(&f["subfolder"]).replace('\\', "/");
                let sub = sub.trim_matches('/');
                rels.push(if sub.is_empty() {
                    moved
                        .get(name)
                        .and_then(Value::as_str)
                        .unwrap_or(name)
                        .to_string()
                } else {
                    format!("{sub}/{name}")
                });
            }
        }
    }
    if let Some(info) = lock(&app.pending).get(pid).cloned() {
        update_meta(app, |m| {
            for r in &rels {
                m.insert(r.clone(), info.clone());
            }
        });
    }
    let urls: Vec<String> = rels
        .iter()
        .map(|r| format!("/media/out/{}", quote(r)))
        .collect();
    lock(&app.finished).insert(pid.to_string(), urls.clone());
    urls
}

pub(crate) fn list(app: &Portal) -> Value {
    organize(app);
    let out = app.cfg().outputs();
    let meta = read_meta(&app.cfg().meta_file()).unwrap_or_default();
    let mut items: Vec<(f64, Value)> = Vec::new();
    let walk = WalkDir::new(&out).into_iter().filter_entry(|e| {
        e.depth() == 0
            || !e.file_type().is_dir()
            || !e.file_name().to_string_lossy().starts_with('_')
    });
    for entry in walk.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((kind, _)) = kind(&name) else {
            continue;
        };
        let Ok(st) = fs::metadata(entry.path()) else {
            continue;
        };
        if !st.is_file() {
            continue;
        }
        let rel = rel(&out, entry.path());
        let parts: Vec<&str> = rel.split('/').collect();
        let modified = st.modified().unwrap_or(std::time::UNIX_EPOCH);
        let day = match parts.get(1) {
            Some(d) if parts.len() > 2 && is_day(d) => d.to_string(),
            _ => util::local(modified).format("%Y-%m-%d").to_string(),
        };
        let m = meta.get(&rel);
        let field = |k: &str, default: Value| m.and_then(|m| m.get(k)).cloned().unwrap_or(default);
        let time = util::mtime_secs(modified);
        items.push((
            time,
            json!({
                "name": name, "rel": rel, "kind": kind,
                "group": if parts.len() > 1 { parts[0] } else { "" }, "date": day,
                "size": st.len(), "time": time, "url": format!("/media/out/{}", quote(&rel)),
                "prompt": field("prompt", json!("")), "template": field("template", json!("")),
                "preset": field("preset", json!("")), "seed": field("seed", Value::Null),
                "fav": util::truthy(&field("fav", Value::Null)),
            }),
        ));
    }
    items.sort_by(|a, b| b.0.total_cmp(&a.0));
    Value::Array(items.into_iter().map(|i| i.1).collect())
}

fn is_day(s: &str) -> bool {
    s.len() == 10
        && s.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

fn existing(app: &Portal, rel: &str) -> Option<std::path::PathBuf> {
    util::safe_join(&app.cfg().outputs(), rel).filter(|f| f.is_file())
}

/// Moves files to Outputs/_Trash, so nothing is lost by accident. Returns how many were moved.
pub(crate) fn delete(app: &Portal, rels: &Value) -> usize {
    let trash = app.cfg().outputs().join("_Trash").join(util::today());
    if fs::create_dir_all(&trash).is_err() {
        return 0;
    }
    let mut gone = Vec::new();
    for r in rels
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let Some(file) = existing(app, r) else {
            continue;
        };
        let name = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let (base, ext) = util::splitext(&name);
        if fs::rename(&file, free_name(&trash, base, ext)).is_ok() {
            gone.push(r.to_string());
        }
    }
    update_meta(app, |m| {
        for r in &gone {
            m.shift_remove(r);
        }
    });
    gone.len()
}

pub(crate) fn favourite(app: &Portal, rel: &str, on: bool) -> bool {
    if existing(app, rel).is_none() {
        return false;
    }
    let mut done = false;
    let saved = update_meta(app, |m| {
        if let Some(entry) = m.entry(rel).or_insert_with(|| json!({})).as_object_mut() {
            entry.insert("fav".into(), json!(on));
            done = true;
        }
    });
    saved && done
}
