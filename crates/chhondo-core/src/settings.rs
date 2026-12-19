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
            overview_hotkey: "Ctrl+Alt+O".into(),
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

impl Settings {
    /// Every global shortcut this configuration asks for, as `(what it does, keys)`.
    pub fn bindings(&self) -> Vec<(String, String)> {
        let mut v = vec![
            ("Open palette".to_string(), self.palette_hotkey.clone()),
            ("Show overview".to_string(), self.overview_hotkey.clone()),
            ("Next desktop".to_string(), self.next_hotkey.clone()),
            ("Previous desktop".to_string(), self.prev_hotkey.clone()),
        ];
        for n in 1..=9 {
            v.push((format!("Go to desktop {n}"), format!("{}+{n}", self.switch_prefix)));
        }
        v
    }

    /// Names of the bindings whose keys differ between `self` and `other`.
    pub fn changed_bindings(&self, other: &Settings) -> Vec<String> {
        self.bindings().into_iter().zip(other.bindings()).filter(|(a, b)| a.1 != b.1).map(|(a, _)| a.0).collect()
    }

    /// Checks every shortcut parses and none are used twice. The message is fit to show the user.
    pub fn validate(&self) -> Result<(), String> {
        let b = self.bindings();
        let mut parsed = vec![];
        for (what, keys) in &b {
            parsed.push(crate::Shortcut::parse(keys).map_err(|e| format!("{what}: {e}"))?);
        }
        if let Some((i, j)) = crate::find_conflicts(&parsed).first() {
            return Err(format!("{} and {} use the same shortcut", b[*i].0, b[*j].0));
        }
        Ok(())
    }
}

#[cfg(test)]
mod validate_tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        assert_eq!(Settings::default().validate(), Ok(()));
    }

    #[test]
    fn duplicate_shortcuts_are_reported_by_name() {
        let s = Settings { next_hotkey: "Alt+Space".into(), ..Default::default() };
        assert_eq!(s.validate(), Err("Open palette and Next desktop use the same shortcut".to_string()));
    }

    #[test]
    fn garbage_shortcut_is_reported() {
        let s = Settings { palette_hotkey: "Ctrl+".into(), ..Default::default() };
        assert!(s.validate().unwrap_err().starts_with("Open palette"));
    }

    #[test]
    fn prefix_collision_with_jump_keys_is_caught() {
        let s = Settings { next_hotkey: "Ctrl+Alt+1".into(), ..Default::default() };
        assert!(s.validate().is_err());
    }
}

#[cfg(test)]
mod changed_tests {
    use super::*;

    #[test]
    fn changed_bindings_lists_only_what_differs() {
        let a = Settings::default();
        let b = Settings { next_hotkey: "Ctrl+Alt+N".into(), autostart: true, ..Default::default() };
        assert_eq!(a.changed_bindings(&b), vec!["Next desktop".to_string()]);
        assert!(a.changed_bindings(&a).is_empty());
    }
}

#[cfg(test)]
mod config_dir_tests {
    #[test]
    fn config_dir_honors_override_env() {
        std::env::set_var("CHHONDO_CONFIG_DIR", "C:/tmp/chhondo-override");
        assert_eq!(crate::paths::config_dir(), std::path::PathBuf::from("C:/tmp/chhondo-override"));
        std::env::remove_var("CHHONDO_CONFIG_DIR");
    }
}
