use std::path::{Path, PathBuf};

/// `%APPDATA%\Chhondo` on Windows, `~/Library/Application Support/Chhondo` on macOS.
pub fn config_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("CHHONDO_CONFIG_DIR") {
        return PathBuf::from(p);
    }
    directories::ProjectDirs::from("", "", "Chhondo")
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Write `contents` to `path` via temp file + rename so readers never see a partial file.
pub fn atomic_write(path: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, contents)?;
    std::fs::rename(&tmp, path)
}

/// Read a TOML file. On parse failure the file is moved to `<name>.bad` and `None` is returned.
pub(crate) fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    match toml::from_str(&text) {
        Ok(v) => Some(v),
        Err(_) => {
            let _ = std::fs::rename(path, path.with_extension("toml.bad"));
            None
        }
    }
}

/// Appends one line to `<dir>/chhondo.log` (best effort; the file is restarted past 256 KB).
/// Release builds have no console, so this is where startup problems are recorded.
pub fn log_line(dir: &Path, msg: &str) {
    let path = dir.join("chhondo.log");
    let _ = std::fs::create_dir_all(dir);
    if std::fs::metadata(&path).map(|m| m.len() > 256 * 1024).unwrap_or(false) {
        let _ = std::fs::remove_file(&path);
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{msg}");
    }
}
