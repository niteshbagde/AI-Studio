//! Code tab: browse one workspace folder; edits are shown as a diff, applied on request with a
//! snapshot, and can be rolled back.

use std::collections::VecDeque;
use std::path::{Component, Path, PathBuf};

use axum::http::StatusCode;
use axum::response::Response;
use hub_core::Snapshot;
use hub_websearch::Plan;
use serde_json::{json, Value};

use crate::util::{self, text};
use crate::{json_response, lock, ok_json, Portal, Shared};

const MAX_FILE: u64 = 1024 * 1024;
const MAX_ENTRIES: usize = 2000;
/// Proposals and undo records kept in memory.
const KEEP: usize = 50;

struct Proposal {
    id: String,
    rel: String,
    file: PathBuf,
    after: String,
    plan: Plan,
}

struct Applied {
    id: String,
    rel: String,
    after: String,
    snapshot: Snapshot,
}

#[derive(Default)]
pub(crate) struct Edits {
    proposed: VecDeque<Proposal>,
    applied: VecDeque<Applied>,
}

type Reply = Result<Value, (StatusCode, String)>;

fn bad(e: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, e.to_string())
}

fn refused(e: &str) -> (StatusCode, String) {
    (StatusCode::FORBIDDEN, e.to_string())
}

fn conflict(e: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::CONFLICT, e.to_string())
}

fn respond(reply: Reply) -> Response {
    match reply {
        Ok(v) => ok_json(v),
        Err((code, error)) => json_response(code, &json!({"ok": false, "error": error})),
    }
}

/// `rel` inside the workspace, after following links. Returns the path and its real location
/// relative to the workspace.
fn resolve(app: &Portal, rel: &str) -> Result<(PathBuf, PathBuf), (StatusCode, String)> {
    let outside = || refused("that path is outside the workspace");
    let ws = app.cfg().workspace;
    let root = ws
        .canonicalize()
        .map_err(|_| bad("the workspace folder does not exist"))?;
    let path = util::safe_join(&ws, rel).ok_or_else(outside)?;
    // A new file does not exist yet, so check the nearest thing that does.
    let mut existing = path.as_path();
    while existing.symlink_metadata().is_err() {
        existing = existing.parent().ok_or_else(outside)?;
    }
    // Fails for a link that points nowhere, which a write would follow.
    let real = existing.canonicalize().map_err(|_| outside())?;
    let mut inside = real
        .strip_prefix(&root)
        .map_err(|_| outside())?
        .to_path_buf();
    if let Ok(rest) = path.strip_prefix(existing) {
        inside.push(rest);
    }
    Ok((path, inside))
}

/// Like `resolve`, but never inside `.git`, whose hooks and config can run programs.
fn writable(app: &Portal, rel: &str) -> Result<PathBuf, (StatusCode, String)> {
    let (path, inside) = resolve(app, rel)?;
    let git = |c: Component| {
        let name = c.as_os_str().to_string_lossy();
        name.trim_end_matches(['.', ' '])
            .eq_ignore_ascii_case(".git")
    };
    if inside.components().any(git) {
        return Err(refused("files under .git cannot be edited"));
    }
    Ok(path)
}

fn read_text(file: &Path) -> Result<String, (StatusCode, String)> {
    let meta =
        std::fs::metadata(file).map_err(|_| (StatusCode::NOT_FOUND, "no such file".into()))?;
    if !meta.is_file() {
        return Err(bad("not a file"));
    }
    if meta.len() > MAX_FILE {
        return Err(bad("the file is larger than 1 MB"));
    }
    let bytes = std::fs::read(file).map_err(bad)?;
    String::from_utf8(bytes)
        .ok()
        .filter(|s| !s.contains('\0'))
        .ok_or_else(|| bad("not a UTF-8 text file"))
}

fn tree(app: &Portal, dir: &str) -> Reply {
    let (path, _) = resolve(app, dir)?;
    let mut entries: Vec<(bool, String, u64)> = std::fs::read_dir(path)
        .map_err(bad)?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            if name == ".git" || name == ".snapshots" {
                return None;
            }
            let meta = std::fs::metadata(e.path()).ok()?;
            Some((!meta.is_dir(), name, meta.len()))
        })
        .collect();
    entries.sort_by_key(|e| (e.0, e.1.to_lowercase()));
    let truncated = entries.len() > MAX_ENTRIES;
    entries.truncate(MAX_ENTRIES);
    let entries: Vec<Value> = entries
        .into_iter()
        .map(|(file, name, size)| json!({"name": name, "dir": !file, "size": size}))
        .collect();
    Ok(json!({"ok": true, "entries": entries, "truncated": truncated}))
}

fn set_workspace(app: &Portal, path: &str) -> Reply {
    let dir = Path::new(path);
    if !dir.is_absolute() || !dir.is_dir() {
        return Err(bad("enter the full path of an existing folder"));
    }
    let change = [("workspace".to_string(), Some(json!(path)))];
    crate::settings::write(&app.cfg(), &change).map_err(conflict)?;
    Ok(json!({"ok": true, "path": path}))
}

fn propose(app: &Portal, rel: &str, content: &str) -> Reply {
    if content.len() as u64 > MAX_FILE {
        return Err(bad("the new content is larger than 1 MB"));
    }
    let file = writable(app, rel)?;
    let mut after = content.to_string();
    if file.exists() {
        // Keep the file's line endings and byte-order mark, so the diff shows real changes.
        let before = read_text(&file)?;
        if before.contains("\r\n") {
            after = after.replace("\r\n", "\n").replace('\n', "\r\n");
        }
        if before.starts_with('\u{feff}') && !after.starts_with('\u{feff}') {
            after.insert(0, '\u{feff}');
        }
    } else if !file.parent().is_some_and(Path::is_dir) {
        return Err(bad("the folder for the new file does not exist"));
    }
    let plan = hub_websearch::dry_run(&file, &after).map_err(bad)?;
    let diff = plan.diff.clone();
    if diff.is_empty() {
        return Ok(json!({"ok": true, "diff": ""}));
    }
    let id = uuid::Uuid::new_v4().simple().to_string();
    let mut edits = lock(&app.edits);
    edits.proposed.push_back(Proposal {
        id: id.clone(),
        rel: rel.into(),
        file,
        after,
        plan,
    });
    if edits.proposed.len() > KEEP {
        edits.proposed.pop_front();
    }
    Ok(json!({"ok": true, "id": id, "diff": diff}))
}

fn apply(app: &Portal, id: &str) -> Reply {
    let mut edits = lock(&app.edits);
    let found = edits.proposed.iter().position(|p| p.id == id);
    let Some(p) = found.and_then(|i| edits.proposed.remove(i)) else {
        return Err((
            StatusCode::NOT_FOUND,
            "no such proposal; review the change again".into(),
        ));
    };
    // The workspace or a link may have changed since the diff was shown.
    if writable(app, &p.rel)? != p.file {
        return Err(conflict("the workspace changed; review the change again"));
    }
    let snapshot = p
        .plan
        .apply(&app.base.root, |file| match std::fs::read_to_string(file) {
            Ok(now) if now == p.after => Ok(()),
            _ => Err("the file does not hold the new content".into()),
        })
        .map_err(conflict)?;
    edits.applied.push_back(Applied {
        id: p.id,
        rel: p.rel,
        after: p.after,
        snapshot,
    });
    if edits.applied.len() > KEEP {
        edits.applied.pop_front();
    }
    Ok(json!({"ok": true, "id": id}))
}

fn rollback(app: &Portal, id: &str) -> Reply {
    let mut edits = lock(&app.edits);
    let Some(i) = edits.applied.iter().position(|a| a.id == id) else {
        return Err((StatusCode::NOT_FOUND, "nothing to roll back".into()));
    };
    let a = &edits.applied[i];
    if writable(app, &a.rel)? != a.snapshot.original {
        return Err(conflict(
            "the workspace changed; restore from .snapshots by hand",
        ));
    }
    // Rolling back would otherwise throw away edits made after Apply.
    if std::fs::read_to_string(&a.snapshot.original)
        .ok()
        .as_deref()
        != Some(a.after.as_str())
    {
        return Err(conflict(
            "the file changed after Apply; it was left as it is",
        ));
    }
    a.snapshot.restore().map_err(bad)?;
    edits.applied.remove(i);
    Ok(json!({"ok": true}))
}

pub(crate) async fn get(app: &Shared, path: &str, query: &str) -> Response {
    let param = |name: &str| {
        url::form_urlencoded::parse(query.as_bytes())
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
            .unwrap_or_default()
    };
    respond(match path {
        "/api/code/workspace" => {
            let ws = app.cfg().workspace;
            Ok(json!({"ok": true, "path": ws, "exists": ws.is_dir()}))
        }
        "/api/code/tree" => tree(app, &param("dir")),
        "/api/code/file" => {
            let rel = param("path");
            resolve(app, &rel)
                .and_then(|(file, _)| read_text(&file))
                .map(|content| json!({"ok": true, "path": rel, "text": content}))
        }
        _ => Err((StatusCode::NOT_FOUND, "not found".into())),
    })
}

pub(crate) async fn post(app: &Shared, path: &str, body: &Value) -> Response {
    respond(match path {
        "/api/code/workspace" => set_workspace(app, text(&body["path"])),
        "/api/code/propose" => match body["content"].as_str() {
            Some(content) => propose(app, text(&body["path"]), content),
            None => Err(bad("no content")),
        },
        "/api/code/apply" => apply(app, text(&body["id"])),
        "/api/code/rollback" => rollback(app, text(&body["id"])),
        _ => Err((StatusCode::NOT_FOUND, "not found".into())),
    })
}
