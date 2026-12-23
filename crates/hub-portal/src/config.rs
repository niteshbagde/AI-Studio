//! Every path and port of the portal: built-in defaults, what is found on this computer, and the
//! user's `settings.json` on top.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use include_dir::{include_dir, Dir};
use serde_json::Value;

/// The web app, compiled into the program.
static WEB: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../apps/desktop/web");

/// One app the Home tab can start.
#[derive(Clone, Debug)]
pub struct AppSpec {
    pub key: String,
    pub name: String,
    pub port: Option<u16>,
    pub url: Option<String>,
    /// Empty: worked out from the settings when the app is launched.
    pub cmd: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub new_console: bool,
}

#[derive(Clone, Debug)]
pub struct PortalConfig {
    /// The data folder: settings.json, Chats/, gallery_meta.json, snapshots. A file placed here
    /// replaces the built-in web file of the same name.
    pub root: PathBuf,
    /// Where generated files go; `root/Outputs` if unset.
    pub outputs_dir: Option<PathBuf>,
    pub port: u16,
    pub comfy_url: String,
    pub comfy_port: u16,
    /// Empty when ComfyUI was not found.
    pub comfy_dir: PathBuf,
    pub ace_url: String,
    pub ace_port: u16,
    /// ACE-Step checkout; `root/engines/ACE-Step-1.5` if unset.
    pub ace_dir: Option<PathBuf>,
    pub lms_url: String,
    pub lms_port: u16,
    /// LM Studio's model folder.
    pub lms_dir: PathBuf,
    /// The LM Studio program; empty when not found.
    pub lms_exe: PathBuf,
    pub lms_cli: PathBuf,
    /// (letter, path) pairs reported as `disk_<letter>` free space.
    pub disks: Vec<(String, PathBuf)>,
    pub apps: Vec<AppSpec>,
    /// Developer override: UI files served from this folder first.
    pub overlay: Option<PathBuf>,
    pub llama_server: PathBuf,
    pub llama_port: u16,
    /// Folders searched for chat GGUF files.
    pub model_dirs: Vec<PathBuf>,
    /// Folder the Code tab may read and edit.
    pub workspace: PathBuf,
    /// Latest-release endpoint of the chat engine download.
    pub engine_api: String,
    /// Hugging Face, used for model search.
    pub hf_url: String,
}

/// `%APPDATA%\LocalAIStudio` on Windows.
fn data_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("LocalAIStudio")
}

pub(crate) fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// A portable or a git checkout of ComfyUI.
pub(crate) fn is_comfy_dir(dir: &Path) -> bool {
    ["main.py", "ComfyUI/main.py", "run_nvidia_gpu.bat", "run_cpu.bat"]
        .iter()
        .any(|f| dir.join(f).is_file())
}

/// The drive letters that exist.
fn drives(exists: impl Fn(&Path) -> bool) -> Vec<(String, PathBuf)> {
    ('C'..='Z')
        .map(|d| (d.to_string(), PathBuf::from(format!("{d}:\\"))))
        .filter(|(_, p)| exists(p))
        .collect()
}

fn find_comfy(drives: &[(String, PathBuf)], homes: &[PathBuf]) -> Option<PathBuf> {
    let names = ["ComfyUI_windows_portable", "ComfyUI"];
    homes
        .iter()
        .chain(drives.iter().map(|d| &d.1))
        .flat_map(|base| names.iter().map(|n| base.join(n)))
        .find(|p| is_comfy_dir(p))
}

impl Default for PortalConfig {
    /// Nothing is looked for on the computer here; see `from_env`.
    fn default() -> Self {
        let root = data_dir();
        let home = dirs::home_dir().unwrap_or_default();
        let app = |key: &str, name: &str, port, url: Option<&str>| AppSpec {
            key: key.into(),
            name: name.into(),
            port,
            url: url.map(Into::into),
            cmd: Vec::new(),
            cwd: None,
            new_console: false,
        };
        let apps = vec![
            app(
                "comfyui",
                "ComfyUI (pictures, videos and 3D)",
                Some(8188),
                Some("http://127.0.0.1:8188"),
            ),
            app(
                "lmstudio",
                "LM Studio (AI chat)",
                Some(1234),
                Some("http://127.0.0.1:1234"),
            ),
            app("acestep", "ACE-Step (music and songs)", Some(8001), None),
        ];
        Self {
            outputs_dir: None,
            port: 7870,
            comfy_url: "http://127.0.0.1:8188".into(),
            comfy_port: 8188,
            comfy_dir: PathBuf::new(),
            ace_url: "http://127.0.0.1:8001".into(),
            ace_port: 8001,
            ace_dir: None,
            lms_url: "http://127.0.0.1:1234".into(),
            lms_port: 1234,
            lms_dir: home.join(".lmstudio").join("models"),
            lms_exe: PathBuf::new(),
            lms_cli: home.join(".lmstudio").join("bin").join(exe("lms")),
            disks: Vec::new(),
            apps,
            overlay: None,
            llama_server: root
                .join("engines")
                .join("llama-cpp")
                .join(exe("llama-server")),
            llama_port: 8091,
            model_dirs: vec![root.join("models")],
            workspace: home.clone(),
            engine_api: "https://api.github.com/repos/ggml-org/llama.cpp/releases/latest".into(),
            hf_url: "https://huggingface.co".into(),
            root,
        }
    }
}

impl PortalConfig {
    /// Defaults plus what is installed here, overridable through `LAH_PORTAL_ROOT` (data folder)
    /// and `LAH_PORTAL_UI` (web files).
    pub fn from_env() -> Self {
        let mut cfg = Self::default();
        if let Some(root) = std::env::var_os("LAH_PORTAL_ROOT") {
            cfg.root = root.into();
            cfg.model_dirs = vec![cfg.root.join("models")];
        }
        cfg.overlay = std::env::var_os("LAH_PORTAL_UI").map(Into::into);

        let documents = dirs::document_dir()
            .unwrap_or_else(|| dirs::home_dir().unwrap_or_default())
            .join("Local AI Studio");
        cfg.outputs_dir = Some(documents.join("Outputs"));
        cfg.workspace = documents.join("Workspace");
        if cfg!(windows) {
            cfg.disks = drives(Path::exists);
        }
        let homes: Vec<PathBuf> = [
            dirs::home_dir(),
            dirs::document_dir(),
            dirs::desktop_dir(),
            dirs::download_dir(),
        ]
        .into_iter()
        .flatten()
        .collect();
        cfg.comfy_dir = find_comfy(&cfg.disks, &homes).unwrap_or_default();
        if let Some(local) = dirs::data_local_dir() {
            let found = ["Programs/LM Studio/LM Studio.exe", "LM-Studio/LM Studio.exe"]
                .iter()
                .map(|p| local.join(p))
                .find(|p| p.is_file());
            cfg.lms_exe = found.unwrap_or_default();
        }
        if let Some(home) = dirs::home_dir() {
            let old = home.join(".cache").join("lm-studio").join("models");
            if old.is_dir() {
                cfg.model_dirs.push(old);
            }
        }
        // A llama-server already on PATH is used until one is downloaded.
        if !cfg.llama_server.is_file() {
            let path = std::env::var_os("PATH").unwrap_or_default();
            let found = std::env::split_paths(&path)
                .map(|d| d.join(exe("llama-server")))
                .find(|p| p.is_file());
            if let Some(found) = found {
                cfg.llama_server = found;
            }
        }
        // Best effort: the tabs that need these report it if they are missing.
        for dir in [&cfg.root, &cfg.outputs(), &cfg.workspace] {
            let _ = std::fs::create_dir_all(dir);
        }
        cfg
    }

    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    /// This configuration with `settings.json` applied. The file is read each time, so edits by
    /// hand take effect at once; a missing or broken file changes nothing.
    pub(crate) fn with_settings(&self) -> Self {
        let mut cfg = self.clone();
        let saved: Value = std::fs::read_to_string(self.settings_file())
            .ok()
            .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();
        let text = |key: &str| saved[key].as_str().filter(|s| !s.is_empty());
        if let Some(v) = text("comfy_dir") {
            cfg.comfy_dir = v.into();
        }
        if let Some(v) = text("llama_server_path") {
            cfg.llama_server = v.into();
        }
        if let Some(v) = text("lmstudio_path") {
            cfg.lms_exe = v.into();
        }
        if let Some(v) = text("ace_dir") {
            cfg.ace_dir = Some(v.into());
        }
        if let Some(v) = text("workspace") {
            cfg.workspace = v.into();
        }
        if let Some(v) = text("outputs_dir").map(PathBuf::from) {
            if v.is_absolute() {
                cfg.outputs_dir = Some(v);
            }
        }
        if let Some(v) = text("ace_url") {
            if let Some(port) = local_port(v) {
                cfg.ace_url = v.trim_end_matches('/').into();
                cfg.ace_port = port;
            }
        }
        match saved["model_dirs"].as_array() {
            Some(dirs) => {
                cfg.model_dirs = dirs
                    .iter()
                    .filter_map(Value::as_str)
                    .map(PathBuf::from)
                    .collect();
            }
            // So that chat models downloaded here are listed.
            None if cfg.lms_dir.is_dir() && !cfg.model_dirs.contains(&cfg.lms_dir) => {
                cfg.model_dirs.push(cfg.lms_dir.clone());
            }
            None => {}
        }
        cfg
    }

    pub fn outputs(&self) -> PathBuf {
        match &self.outputs_dir {
            Some(dir) => dir.clone(),
            None => self.root.join("Outputs"),
        }
    }

    pub fn meta_file(&self) -> PathBuf {
        self.root.join("gallery_meta.json")
    }

    /// Empty when ComfyUI is not set up.
    pub fn comfy_models(&self) -> PathBuf {
        let dir = &self.comfy_dir;
        if dir.as_os_str().is_empty() {
            PathBuf::new()
        } else if dir.join("main.py").is_file() {
            dir.join("models")
        } else {
            dir.join("ComfyUI").join("models")
        }
    }

    pub fn engine_dir(&self) -> PathBuf {
        match &self.ace_dir {
            Some(dir) => dir.clone(),
            None => self.root.join("engines").join("ACE-Step-1.5"),
        }
    }

    pub fn refs_dir(&self) -> PathBuf {
        self.root.join("music_refs")
    }

    /// A web file from the developer folder, the data folder or the program itself, in that order.
    pub(crate) fn find_asset(&self, rel: &str) -> Option<Asset> {
        let rel = rel.trim_start_matches('/');
        for base in self.overlay.iter().chain([&self.root]) {
            let mut file = crate::util::safe_join(base, rel)?;
            if file.is_dir() {
                file.push("index.html");
            }
            if file.is_file() {
                return Some(Asset::File(file));
            }
        }
        let mut path = crate::util::safe_join(Path::new(""), rel)?;
        if path.as_os_str().is_empty() {
            path.push("index.html");
        }
        let file = WEB.get_file(&path)?;
        Some(Asset::Built(path, file.contents()))
    }

    /// The content of a web file, without its byte-order mark.
    pub(crate) fn read_asset(&self, rel: &str) -> Option<String> {
        let bytes = match self.find_asset(rel)? {
            Asset::File(path) => Cow::Owned(std::fs::read(path).ok()?),
            Asset::Built(_, data) => Cow::Borrowed(data),
        };
        let text = String::from_utf8_lossy(&bytes);
        Some(text.trim_start_matches('\u{feff}').to_string())
    }
}

pub(crate) enum Asset {
    File(PathBuf),
    Built(PathBuf, &'static [u8]),
}

/// The port of an `http://127.0.0.1:<port>` address; other hosts are not accepted.
pub(crate) fn local_port(address: &str) -> Option<u16> {
    let url = url::Url::parse(address).ok()?;
    let local = matches!(url.host_str(), Some("127.0.0.1" | "localhost"));
    let bare = url.path() == "/" && url.query().is_none() && url.username().is_empty();
    (url.scheme() == "http" && local && bare)
        .then(|| url.port())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_existing_drives_are_listed() {
        let found = drives(|p| p.starts_with("C:\\") || p == Path::new("F:\\"));
        let letters: Vec<_> = found.iter().map(|d| d.0.as_str()).collect();
        assert_eq!(letters, ["C", "F"]);
        assert!(drives(|_| false).is_empty());
    }

    #[test]
    fn comfy_is_found_only_where_it_is() {
        let tmp = tempfile::tempdir().unwrap();
        let homes = [tmp.path().to_path_buf()];
        std::fs::create_dir_all(tmp.path().join("ComfyUI")).unwrap();
        assert_eq!(find_comfy(&[], &homes), None, "an empty folder is not ComfyUI");
        std::fs::write(tmp.path().join("ComfyUI/main.py"), "").unwrap();
        assert_eq!(find_comfy(&[], &homes), Some(tmp.path().join("ComfyUI")));
    }

    #[test]
    fn defaults_name_no_particular_computer() {
        let cfg = PortalConfig::default();
        assert!(cfg.comfy_dir.as_os_str().is_empty() && cfg.comfy_models().as_os_str().is_empty());
        assert!(cfg.overlay.is_none() && cfg.disks.is_empty());
        assert_eq!(cfg.apps.len(), 3);
        assert!(cfg.apps.iter().all(|a| a.cmd.is_empty()));
    }
}
