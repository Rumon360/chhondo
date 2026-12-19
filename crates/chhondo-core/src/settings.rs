use crate::paths::{atomic_write, read_toml};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const FILE: &str = "settings.toml";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub palette_hotkey: String,
    pub overview_hotkey: String,
    /// Modifier prefix; the digits 1–9 are appended to jump to that desktop.
    pub switch_prefix: String,
    pub next_hotkey: String,
    pub prev_hotkey: String,
    pub autostart: bool,
    /// Keys this version doesn't know about; written back unchanged.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            palette_hotkey: "Alt+Space".into(),
            overview_hotkey: "Ctrl+Alt+Tab".into(),
            switch_prefix: "Ctrl+Alt".into(),
            next_hotkey: "Ctrl+Alt+Right".into(),
            prev_hotkey: "Ctrl+Alt+Left".into(),
            autostart: false,
            extra: toml::Table::new(),
        }
    }
}

impl Settings {
    fn path(dir: &Path) -> PathBuf {
        dir.join(FILE)
    }

    /// Never fails: missing or corrupt files give defaults (corrupt ones are kept as `.bad`).
    pub fn load(dir: &Path) -> Settings {
        read_toml(&Self::path(dir)).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        atomic_write(&Self::path(dir), &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("chhondo-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn settings_round_trip() {
        let d = tmp("rt");
        let s = Settings { autostart: true, palette_hotkey: "Ctrl+Space".into(), ..Default::default() };
        s.save(&d).unwrap();
        assert_eq!(Settings::load(&d), s);
    }

    #[test]
    fn missing_file_returns_defaults() {
        assert_eq!(Settings::load(&tmp("missing")), Settings::default());
    }

    #[test]
    fn corrupt_settings_falls_back_and_writes_bad_backup() {
        let d = tmp("bad");
        std::fs::write(d.join("settings.toml"), "autostart = [[[").unwrap();
        assert_eq!(Settings::load(&d), Settings::default());
        assert!(d.join("settings.toml.bad").exists());
    }

    #[test]
    fn unknown_keys_preserved_on_save() {
        let d = tmp("extra");
        std::fs::write(d.join("settings.toml"), "autostart = true\nfuture_key = \"x\"\n").unwrap();
        let s = Settings::load(&d);
        assert!(s.autostart);
        s.save(&d).unwrap();
        assert!(std::fs::read_to_string(d.join("settings.toml")).unwrap().contains("future_key"));
    }

    #[test]
    fn unwritable_dir_save_returns_err_not_panic() {
        let d = tmp("ro");
        let blocker = d.join("file");
        std::fs::write(&blocker, "x").unwrap();
        // parent "directory" is actually a file
        assert!(Settings::default().save(&blocker.join("sub")).is_err());
    }
}
