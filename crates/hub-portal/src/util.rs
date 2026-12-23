use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde_json::Value;
use tokio::process::Command;

/// Same safe set as Python's `urllib.parse.quote`.
const QUOTE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'_')
    .remove(b'.')
    .remove(b'-')
    .remove(b'~')
    .remove(b'/');

pub fn quote(s: &str) -> String {
    utf8_percent_encode(s, QUOTE).to_string()
}

pub fn unquote(s: &str) -> String {
    percent_decode_str(s).decode_utf8_lossy().into_owned()
}

/// Join an untrusted relative path under `base`. `None` for anything that could leave it:
/// absolute paths, `..`, drive letters / NTFS streams.
pub fn safe_join(base: &Path, rel: &str) -> Option<PathBuf> {
    let rel = rel.replace('\\', "/");
    if rel.starts_with('/') {
        return None;
    }
    let mut out = base.to_path_buf();
    for part in rel.split('/') {
        match part {
            "" | "." => {}
            p if p.contains(':') || p.contains('\0') => return None,
            // Windows drops trailing dots and spaces, so ".. " is also "..".
            p if p.starts_with("..") && p.trim_end_matches(['.', ' ']).is_empty() => return None,
            p => out.push(p),
        }
    }
    Some(out)
}

/// A plain file name with no directory part.
pub fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['/', '\\', ':', '\0'])
        && !name.trim_end_matches(['.', ' ']).is_empty()
}

pub fn basename(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}

/// Python's `os.path.splitext` for a bare file name.
pub fn splitext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if name[..i].chars().any(|c| c != '.') => name.split_at(i),
        _ => (name, ""),
    }
}

pub fn round_to(x: f64, places: i32) -> f64 {
    let f = 10f64.powi(places);
    (x * f).round() / f
}

/// Python truthiness for a JSON value.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

pub fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

/// Python `float(v)`.
pub fn float(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        _ => None,
    }
}

pub fn mtime_secs(t: SystemTime) -> f64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn local(t: SystemTime) -> chrono::DateTime<chrono::Local> {
    t.into()
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// `dir/base+ext`, or `dir/base_N+ext` if taken.
pub fn free_name(dir: &Path, base: &str, ext: &str) -> PathBuf {
    let mut dest = dir.join(format!("{base}{ext}"));
    let mut i = 1;
    while dest.exists() {
        dest = dir.join(format!("{base}_{i}{ext}"));
        i += 1;
    }
    dest
}

/// Write through a temporary file and rename, so readers never see half a file.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", uuid::Uuid::new_v4().simple()));
    let tmp = path.with_file_name(name);
    let written = std::fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(data)?;
        f.sync_all()
    });
    let mut result = written;
    if result.is_ok() {
        // On Windows the rename fails while another process has the target open.
        for _ in 0..20 {
            result = std::fs::rename(&tmp, path);
            if result.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// A child process that does not flash a console window from the GUI app.
pub fn hidden(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    cmd
}

/// `os.startfile` for a folder.
pub fn open_folder(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        Command::new("explorer")
            .arg(path)
            .spawn()
            .map(drop)
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        Err("Opening folders is only supported on Windows.".into())
    }
}

pub async fn port_open(port: u16) -> bool {
    let connect = tokio::net::TcpStream::connect(("127.0.0.1", port));
    matches!(
        tokio::time::timeout(Duration::from_millis(300), connect).await,
        Ok(Ok(_))
    )
}

/// GET a JSON document with curl, which ships with Windows and brings its own TLS.
pub async fn curl_json(url: &str) -> Result<Value, String> {
    let mut cmd = hidden("curl");
    cmd.args(["-sSfL", "--max-time", "30", "-H", "User-Agent: LocalAIStudio", "--", url])
        .kill_on_drop(true);
    let out = cmd.output().await.map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
}

/// Download to a file; gives up if the transfer stalls for a minute.
pub async fn curl_to(url: &str, dest: &Path) -> Result<(), String> {
    let mut cmd = hidden("curl");
    cmd.args(["-sSfL", "--connect-timeout", "30", "--speed-limit", "1024", "--speed-time", "60", "-o"])
        .arg(dest)
        .arg("--")
        .arg(url)
        .kill_on_drop(true);
    let out = cmd.output().await.map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("the download failed: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}
