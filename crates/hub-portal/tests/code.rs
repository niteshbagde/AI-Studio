//! Code tab: the workspace boundary, and apply / rollback.

mod common;

use std::fs;
use std::path::PathBuf;

use common::*;
use serde_json::{json, Value};

struct Setup {
    tmp: tempfile::TempDir,
    work: PathBuf,
    c: Client,
}

async fn setup() -> Setup {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = config(tmp.path());
    let work = cfg.workspace.clone();
    write(work.join("src/a.txt"), "one\ntwo\n");
    write(work.join(".git/config"), "[core]\n");
    write(tmp.path().join("secret.txt"), "secret");
    let c = start(cfg).await;
    Setup { tmp, work, c }
}

impl Setup {
    async fn propose(&self, path: &str, content: &str) -> (u16, Value) {
        self.c.post("/api/code/propose", json!({"path": path, "content": content})).await
    }
    async fn act(&self, action: &str, id: &Value) -> (u16, Value) {
        self.c.post(&format!("/api/code/{action}"), json!({"id": id})).await
    }
    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.work.join(path)).unwrap()
    }
}

#[tokio::test]
async fn tree_and_file() {
    let s = setup().await;
    let tree = s.c.get("/api/code/tree").await;
    assert_eq!(tree["entries"], json!([{"name": "src", "dir": true, "size": tree["entries"][0]["size"]}]));
    assert_eq!(s.c.get("/api/code/tree?dir=src").await["entries"][0]["name"], "a.txt");
    assert_eq!(s.c.get("/api/code/file?path=src/a.txt").await["text"], "one\ntwo\n");
    write(s.work.join("bin"), [0u8, 159, 146]);
    write(s.work.join("big"), vec![b'a'; 1024 * 1024 + 1]);
    for (path, code) in [("bin", 400), ("big", 400), ("src", 400), ("nope", 404)] {
        let res = s.c.raw_get(&format!("/api/code/file?path={path}"), None).await;
        assert_eq!(res.status(), code, "{path}");
    }
}

#[tokio::test]
async fn paths_outside_the_workspace_are_refused() {
    let s = setup().await;
    let absolute = s.tmp.path().join("secret.txt").to_string_lossy().into_owned();
    let mut bad = vec![
        "../secret.txt".to_string(),
        "src/../../secret.txt".to_string(),
        "..\\secret.txt".to_string(),
        ".. /secret.txt".to_string(),
        "C:\\secret.txt".to_string(),
        absolute,
    ];
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(s.tmp.path(), s.work.join("out")).unwrap();
        symlink(s.tmp.path().join("new.txt"), s.work.join("dangling")).unwrap();
        symlink(s.work.join(".git"), s.work.join("hidden")).unwrap();
        bad.extend(["out/secret.txt", "out/new.txt", "dangling"].map(String::from));
        assert_eq!(s.propose("hidden/config", "x").await.0, 403);
    }
    for path in &bad {
        let query: String = url::form_urlencoded::byte_serialize(path.as_bytes()).collect();
        for route in ["file?path", "tree?dir"] {
            let res = s.c.raw_get(&format!("/api/code/{route}={query}"), None).await;
            assert_eq!(res.status(), 403, "{route} {path}");
        }
        assert_eq!(s.propose(path, "x").await.0, 403, "{path}");
    }
    for path in [".git/config", ".GIT/hooks/pre-commit", ".git./config"] {
        assert_ne!(s.propose(path, "x").await.0, 200, "{path}");
    }
    assert_eq!(s.read(".git/config"), "[core]\n");
    assert_eq!(fs::read_to_string(s.tmp.path().join("secret.txt")).unwrap(), "secret");
    assert!(!s.tmp.path().join("new.txt").exists());
}

#[tokio::test]
async fn diff_apply_and_rollback() {
    let s = setup().await;
    let (code, v) = s.propose("src/a.txt", "one\nTWO\n").await;
    assert_eq!(code, 200, "{v}");
    let diff = v["diff"].as_str().unwrap();
    assert!(diff.contains("-two\n") && diff.contains("+TWO\n"), "{diff}");
    assert_eq!(s.read("src/a.txt"), "one\ntwo\n", "proposing writes nothing");

    let id = v["id"].clone();
    assert_eq!(s.act("apply", &id).await.0, 200);
    assert_eq!(s.read("src/a.txt"), "one\nTWO\n");
    assert_eq!(s.act("apply", &id).await.0, 404, "only once");
    assert_eq!(s.act("rollback", &id).await.0, 200);
    assert_eq!(s.read("src/a.txt"), "one\ntwo\n");
    assert_eq!(s.act("rollback", &id).await.0, 404);
    assert_eq!(s.act("apply", &json!("made-up")).await.0, 404);
    assert_eq!(s.propose("src/a.txt", "one\ntwo\n").await.1["diff"], "");
}

#[tokio::test]
async fn newer_edits_are_never_overwritten() {
    let s = setup().await;
    let (_, v) = s.propose("src/a.txt", "model\n").await;
    write(s.work.join("src/a.txt"), "mine\n");
    let (code, e) = s.act("apply", &v["id"]).await;
    assert_eq!(code, 409, "{e}");
    assert_eq!(s.read("src/a.txt"), "mine\n");

    let (_, v) = s.propose("src/a.txt", "model\n").await;
    assert_eq!(s.act("apply", &v["id"]).await.0, 200);
    write(s.work.join("src/a.txt"), "mine again\n");
    assert_eq!(s.act("rollback", &v["id"]).await.0, 409);
    assert_eq!(s.read("src/a.txt"), "mine again\n");
}

#[tokio::test]
async fn new_files_and_line_endings() {
    let s = setup().await;
    let (_, v) = s.propose("src/new.txt", "hi\n").await;
    assert_eq!(s.act("apply", &v["id"]).await.0, 200);
    assert_eq!(s.read("src/new.txt"), "hi\n");
    assert_eq!(s.act("rollback", &v["id"]).await.0, 200);
    assert!(!s.work.join("src/new.txt").exists());
    assert_eq!(s.propose("no/such/dir.txt", "x").await.0, 400);

    write(s.work.join("win.txt"), "\u{feff}a\r\nb\r\n");
    let (_, v) = s.propose("win.txt", "a\nc\n").await;
    assert_eq!(s.act("apply", &v["id"]).await.0, 200);
    assert_eq!(s.read("win.txt"), "\u{feff}a\r\nc\r\n");
}

#[tokio::test]
async fn workspace_can_be_changed_and_pending_edits_do_not_follow() {
    let s = setup().await;
    let (_, v) = s.propose("src/a.txt", "x\n").await;
    let other = s.tmp.path().join("other");
    write(other.join("src/a.txt"), "other\n");
    for bad in ["relative", "/no/such/folder"] {
        assert_eq!(s.c.post("/api/code/workspace", json!({"path": bad})).await.0, 400);
    }
    assert_eq!(s.c.post("/api/code/workspace", json!({"path": other})).await.0, 200);
    assert_eq!(s.c.get("/api/code/file?path=src/a.txt").await["text"], "other\n");
    assert_eq!(s.act("apply", &v["id"]).await.0, 409);
    assert_eq!(s.read("src/a.txt"), "one\ntwo\n");

    // A settings file the user broke by hand is left alone.
    let settings = s.tmp.path().join("portal/settings.json");
    write(&settings, "{ broken");
    assert_eq!(s.c.post("/api/code/workspace", json!({"path": other})).await.0, 409);
    assert_eq!(fs::read_to_string(settings).unwrap(), "{ broken");
}
