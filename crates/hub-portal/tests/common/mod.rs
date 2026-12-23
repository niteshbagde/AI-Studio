//! Temp portal folder, server on a free port, and helpers.
#![allow(dead_code)]

use std::fs;
use std::net::TcpListener;
use std::path::Path;

use axum::Router;
use hub_portal::{AppSpec, PortalConfig};
use serde_json::Value;

pub fn write(path: impl AsRef<Path>, data: impl AsRef<[u8]>) {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
}

/// A port nothing listens on.
pub fn closed_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Config with every path inside `dir` and every service down.
pub fn config(dir: &Path) -> PortalConfig {
    let mut cfg = PortalConfig::default();
    cfg.root = dir.join("portal");
    cfg.comfy_dir = dir.join("comfy");
    cfg.lms_dir = dir.join("lms");
    cfg.lms_cli = dir.join("no-lms");
    cfg.disks = vec![];
    cfg.overlay = None;
    cfg.llama_server = dir.join("no-llama-server");
    cfg.llama_port = closed_port();
    cfg.model_dirs = vec![dir.join("models")];
    cfg.workspace = dir.join("work");
    for port in [&mut cfg.comfy_port, &mut cfg.ace_port, &mut cfg.lms_port] {
        *port = closed_port();
    }
    cfg.comfy_url = format!("http://127.0.0.1:{}", cfg.comfy_port);
    cfg.ace_url = format!("http://127.0.0.1:{}", cfg.ace_port);
    cfg.lms_url = format!("http://127.0.0.1:{}", cfg.lms_port);
    for app in &mut cfg.apps {
        app.port = app.port.map(|_| closed_port());
        app.cmd = vec![dir.join("no-such-program").to_string_lossy().into_owned()];
        app.cwd = None;
        app.new_console = false;
    }
    fs::create_dir_all(cfg.outputs()).unwrap();
    cfg
}

pub fn app_mut<'a>(cfg: &'a mut PortalConfig, key: &str) -> &'a mut AppSpec {
    cfg.apps.iter_mut().find(|a| a.key == key).unwrap()
}

/// Serve a router on a free port; returns the port.
pub async fn spawn(router: Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    port
}

pub struct Client {
    pub base: String,
    pub port: u16,
    http: reqwest::Client,
}

pub async fn start(cfg: PortalConfig) -> Client {
    let port = spawn(hub_portal::router(cfg)).await;
    Client {
        base: format!("http://127.0.0.1:{port}"),
        port,
        http: reqwest::Client::builder().no_proxy().build().unwrap(),
    }
}

impl Client {
    pub async fn raw_get(&self, path: &str, range: Option<&str>) -> reqwest::Response {
        let mut req = self.http.get(format!("{}{path}", self.base));
        if let Some(r) = range {
            req = req.header("Range", r);
        }
        req.send().await.unwrap()
    }

    pub async fn get(&self, path: &str) -> Value {
        let res = self.raw_get(path, None).await;
        assert_eq!(res.status(), 200, "GET {path}");
        res.json().await.unwrap()
    }

    pub async fn post(&self, path: &str, body: Value) -> (u16, Value) {
        let res = self
            .http
            .post(format!("{}{path}", self.base))
            .body(body.to_string())
            .send()
            .await
            .unwrap();
        (
            res.status().as_u16(),
            res.json().await.unwrap_or(Value::Null),
        )
    }
}
