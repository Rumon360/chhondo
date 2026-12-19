use std::path::{Path, PathBuf};

/// `%APPDATA%\Chhondo` on Windows, `~/Library/Application Support/Chhondo` on macOS.
pub fn config_dir() -> PathBuf {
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
