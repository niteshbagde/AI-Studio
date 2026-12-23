//! Every GET response must have the key structure the web pages were written against.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;

use common::*;
use serde_json::{json, Value};

fn golden(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests_live/fixtures")
        .join(name);
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// path -> JSON types seen there. Array items share the path "[]".
fn shape(v: &Value, path: &str, out: &mut BTreeMap<String, BTreeSet<&'static str>>) {
    out.entry(path.to_string()).or_default().insert(kind(v));
    match v {
        Value::Object(o) => o
            .iter()
            .for_each(|(k, v)| shape(v, &format!("{path}.{k}"), out)),
        Value::Array(a) => a.iter().for_each(|v| shape(v, &format!("{path}[]"), out)),
        _ => {}
    }
}

/// Keys that every object of a top-level list has.
fn common_keys(v: &Value) -> BTreeSet<String> {
    let mut items = v
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object);
    let first: BTreeSet<String> = items
        .next()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    items.fold(first, |acc, o| {
        acc.into_iter().filter(|k| o.contains_key(k)).collect()
    })
}

fn assert_shape(name: &str, got: &Value) {
    let want = golden(name);
    let (mut w, mut g) = (BTreeMap::new(), BTreeMap::new());
    shape(&want, "$", &mut w);
    shape(got, "$", &mut g);
    assert_eq!(
        g.keys().collect::<Vec<_>>(),
        w.keys().collect::<Vec<_>>(),
        "{name}: key structure"
    );
    for (path, types) in &g {
        assert!(
            types.is_subset(&w[path]),
            "{name} {path}: got {types:?}, expected {:?}",
            w[path]
        );
    }
    assert_eq!(
        common_keys(got),
        common_keys(&want),
        "{name}: keys every item has"
    );
}

fn without(mut v: Value, keys: &[&str]) -> Value {
    for item in v.as_array_mut().unwrap() {
        for k in keys {
            item.as_object_mut().unwrap().remove(*k);
        }
    }
    v
}

#[tokio::test]
async fn get_responses_match_python() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = config(tmp.path());
    let root = cfg.root.clone();

    let presets = without(golden("api_studio_presets.json"), &["available"]);
    for p in presets.as_array().unwrap() {
        write(
            root.join("workflows").join(p["file"].as_str().unwrap()),
            "{}",
        );
    }
    write(
        root.join("workflows/presets.json"),
        format!("\u{feff}{presets}"),
    );
    let catalog = without(golden("api_catalog.json"), &["installed", "partial"]);
    write(root.join("models_catalog.json"), catalog.to_string());
    write(root.join("ai_memory/checkpoints/01.md"), "# one\r\ntwo\r\n");
    write(cfg.lms_dir.join("a/model.gguf"), "x");
    write(cfg.comfy_models().join("unet/b.safetensors"), "x");
    write(root.join("Outputs/Videos/2026-11-25/a.mp4"), "video");
    write(root.join("Outputs/loose.png"), "png");
    write(root.join("Outputs/_Trash/2026-11-25/gone.png"), "png");
    write(
        root.join("gallery_meta.json"),
        json!({"Videos/2026-11-25/a.mp4": {"prompt": "fox", "template": "t", "preset": "p", "seed": 5}}).to_string(),
    );
    write(root.join("music_refs/1124_a b.wav"), "x");
    write(cfg.engine_dir().join(".venv/Scripts/python.exe"), "");

    // ComfyUI "running", as in the fixtures.
    let comfy = TcpListener::bind("127.0.0.1:0").unwrap();
    cfg.comfy_port = comfy.local_addr().unwrap().port();
    app_mut(&mut cfg, "comfyui").port = Some(cfg.comfy_port);
    cfg.disks = ["C", "D", "E"]
        .iter()
        .map(|d| (d.to_string(), tmp.path().to_path_buf()))
        .collect();
    let comfy_url = app_mut(&mut cfg, "comfyui").url.clone();
    assert_eq!(comfy_url.as_deref(), Some("http://127.0.0.1:8188"));

    let c = start(cfg).await;
    for (path, name) in [
        ("/api/status", "api_status.json"),
        ("/api/studio/presets", "api_studio_presets.json"),
        ("/api/catalog", "api_catalog.json"),
        ("/api/checkpoints", "api_checkpoints.json"),
        ("/api/downloads", "api_downloads.json"),
        ("/api/folders", "api_folders.json"),
        ("/api/gallery", "api_gallery.json"),
        ("/api/models", "api_models.json"),
        ("/api/music/job?id=abc", "api_music_job.json"),
        ("/api/music/models", "api_music_models.json"),
        ("/api/music/refs", "api_music_refs.json"),
        ("/api/music/status", "api_music_status.json"),
    ] {
        assert_shape(name, &c.get(path).await);
    }

    assert_eq!(c.get("/api/launchstate").await, json!({}));
    let (code, reply) = c.post("/api/launch/comfyui", json!({})).await;
    assert_eq!(
        (code, reply),
        (200, json!({"ok": true, "note": "already running"}))
    );
    let mut state = json!({});
    for _ in 0..100 {
        state = c.get("/api/launchstate").await;
        if state["comfyui"]["phase"] == "done" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    }
    assert_shape("api_launchstate.json", &state);
    assert_eq!(state, golden("api_launchstate.json"));

    // Values that are fixed by the program rather than by the machine.
    assert_eq!(c.get("/api/folders").await, golden("api_folders.json"));
    let models = c.get("/api/music/models").await;
    for (got, want) in models["models"].as_array().unwrap().iter().zip(
        golden("api_music_models.json")["models"]
            .as_array()
            .unwrap(),
    ) {
        for k in ["id", "name", "steps", "max_steps", "cfg", "fits", "note"] {
            assert_eq!(got[k], want[k]);
        }
    }
    assert_eq!(c.get("/api/checkpoints").await[0]["text"], "# one\ntwo\n");
    let gallery = c.get("/api/gallery").await;
    assert_eq!(
        gallery.as_array().unwrap().len(),
        2,
        "_Trash is hidden: {gallery}"
    );
    assert!(gallery
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["rel"].as_str().unwrap().starts_with("Images/")));
}
