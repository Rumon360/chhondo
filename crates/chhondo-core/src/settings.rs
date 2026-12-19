use crate::{
    model::{Desktop, DesktopId},
    paths::{atomic_write, read_toml},
    shortcut::{find_conflicts, Shortcut},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

const FILE: &str = "settings.toml";

/// Which colors the app uses. `System` follows the OS and is the default; unknown values read as `System`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    #[serde(other)]
    System,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];

    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "System",
            ThemeMode::Light => "Light",
            ThemeMode::Dark => "Dark",
        }
    }

    /// The next mode in System → Light → Dark order.
    pub fn next(self) -> ThemeMode {
        match self {
            ThemeMode::System => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::System,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub palette_hotkey: String,
    pub overview_hotkey: String,
    /// Modifier prefix for the default jump keys; the digit 1–9 is appended.
    pub switch_prefix: String,
    pub next_hotkey: String,
    pub prev_hotkey: String,
    pub autostart: bool,
    pub theme: ThemeMode,
    /// Custom shortcut per desktop, keyed by the desktop's ID (so it survives reordering).
    pub desktop_keys: BTreeMap<String, String>,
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
            theme: ThemeMode::System,
            desktop_keys: BTreeMap::new(),
            extra: toml::Table::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BindingAction {
    Palette,
    Overview,
    Next,
    Prev,
    Desktop(DesktopId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub what: String,
    pub keys: String,
    pub action: BindingAction,
    /// True for the automatic Ctrl+Alt+N key of a desktop with no custom key.
    pub is_default: bool,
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

    pub fn custom_key(&self, id: &DesktopId) -> Option<&str> {
        self.desktop_keys.get(&id.0).map(String::as_str).filter(|k| !k.trim().is_empty())
    }

    pub fn default_key(&self, index: usize) -> Option<String> {
        (index < 9).then(|| format!("{}+{}", self.switch_prefix, index + 1))
    }

    /// Every global shortcut for the given desktops. A desktop with a custom key uses it; the others
    /// keep their default jump key unless a custom key already uses those exact keys.
    pub fn all_bindings(&self, desktops: &[Desktop]) -> Vec<Binding> {
        let fixed = |what: &str, keys: &str, action| Binding { what: what.into(), keys: keys.into(), action, is_default: false };
        let mut v = vec![
            fixed("Search desktops", &self.palette_hotkey, BindingAction::Palette),
            fixed("Open settings", &self.overview_hotkey, BindingAction::Overview),
            fixed("Next desktop", &self.next_hotkey, BindingAction::Next),
            fixed("Previous desktop", &self.prev_hotkey, BindingAction::Prev),
        ];
        let norm = |k: &str| Shortcut::parse(k).map(|s| s.to_string()).unwrap_or_else(|_| k.to_string());
        let custom: Vec<String> = desktops.iter().filter_map(|d| self.custom_key(&d.id)).map(norm).collect();
        for d in desktops {
            let name = crate::commands::display_name(d);
            if let Some(k) = self.custom_key(&d.id) {
                v.push(Binding { what: format!("Go to {name}"), keys: k.to_string(), action: BindingAction::Desktop(d.id.clone()), is_default: false });
            } else if let Some(k) = self.default_key(d.index) {
                if !custom.contains(&norm(&k)) {
                    v.push(Binding { what: format!("Go to {name}"), keys: k, action: BindingAction::Desktop(d.id.clone()), is_default: true });
                }
            }
        }
        v
    }

    pub fn orphaned_keys(&self, desktops: &[Desktop]) -> Vec<(String, String)> {
        self.desktop_keys
            .iter()
            .filter(|(id, k)| !k.trim().is_empty() && !desktops.iter().any(|d| &d.id.0 == *id))
            .map(|(i, k)| (i.clone(), k.clone()))
            .collect()
    }

    pub fn changed_bindings(&self, other: &Settings, desktops: &[Desktop]) -> Vec<String> {
        let (a, b) = (self.all_bindings(desktops), other.all_bindings(desktops));
        let mut out = vec![];
        for nb in &b {
            if !a.iter().any(|ob| ob.action == nb.action && ob.keys == nb.keys) {
                out.push(nb.what.clone());
            }
        }
        out
    }

    /// Checks every shortcut parses and none are used twice. The message is fit to show the user.
    pub fn validate(&self, desktops: &[Desktop]) -> Result<(), String> {
        let b = self.all_bindings(desktops);
        let mut parsed = vec![];
        for x in &b {
            parsed.push(Shortcut::parse(&x.keys).map_err(|e| format!("{}: {e}", x.what))?);
        }
        if let Some((i, j)) = find_conflicts(&parsed).first() {
            return Err(format!("{} and {} use the same shortcut", b[*i].what, b[*j].what));
        }
        Ok(())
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

    fn desks(n: usize) -> Vec<Desktop> {
        (0..n).map(|i| Desktop { id: DesktopId(format!("d{i}")), index: i, name: String::new(), is_current: i == 0 }).collect()
    }

    #[test]
    fn settings_round_trip() {
        let d = tmp("rt");
        let mut s = Settings { autostart: true, palette_hotkey: "Ctrl+Space".into(), ..Default::default() };
        s.desktop_keys.insert("d1".into(), "Ctrl+Alt+M".into());
        s.save(&d).unwrap();
        assert_eq!(Settings::load(&d), s);
    }

    #[test]
    fn theme_defaults_to_system_and_round_trips() {
        assert_eq!(Settings::default().theme, ThemeMode::System);
        let d = tmp("theme");
        Settings { theme: ThemeMode::Light, ..Default::default() }.save(&d).unwrap();
        assert_eq!(Settings::load(&d).theme, ThemeMode::Light);
    }

    #[test]
    fn unknown_theme_value_reads_as_system_without_discarding_the_file() {
        let d = tmp("theme-unknown");
        std::fs::write(d.join("settings.toml"), "autostart = true\ntheme = \"sepia\"\n").unwrap();
        let s = Settings::load(&d);
        assert_eq!(s.theme, ThemeMode::System);
        assert!(s.autostart);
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
        assert!(Settings::default().save(&blocker.join("sub")).is_err());
    }

    #[test]
    fn custom_key_overrides_default_for_that_desktop() {
        let mut s = Settings::default();
        s.desktop_keys.insert("d1".into(), "Ctrl+Alt+M".into());
        let b = s.all_bindings(&desks(3));
        let d1 = b.iter().find(|x| x.action == BindingAction::Desktop(DesktopId("d1".into()))).unwrap();
        assert_eq!(d1.keys, "Ctrl+Alt+M");
        assert!(!d1.is_default);
        let d2 = b.iter().find(|x| x.action == BindingAction::Desktop(DesktopId("d2".into()))).unwrap();
        assert_eq!((d2.keys.as_str(), d2.is_default), ("Ctrl+Alt+3", true));
    }

    #[test]
    fn custom_key_follows_the_desktop_when_it_moves_position() {
        let mut s = Settings::default();
        s.desktop_keys.insert("d2".into(), "Ctrl+Alt+M".into());
        let mut ds = desks(3);
        ds.swap(1, 2);
        ds[0].index = 0;
        ds[1].index = 1;
        ds[2].index = 2;
        let b = s.all_bindings(&ds);
        assert!(b.iter().any(|x| x.action == BindingAction::Desktop(DesktopId("d2".into())) && x.keys == "Ctrl+Alt+M"));
    }

    #[test]
    fn default_jump_key_skipped_when_a_custom_key_uses_it() {
        let mut s = Settings::default();
        s.desktop_keys.insert("d2".into(), "ctrl+alt+1".into()); // desktop 3 takes desktop 1's default key
        assert_eq!(s.validate(&desks(3)), Ok(()));
        let b = s.all_bindings(&desks(3));
        assert!(!b.iter().any(|x| x.action == BindingAction::Desktop(DesktopId("d0".into()))), "d0 loses its default");
    }

    #[test]
    fn custom_key_colliding_with_a_fixed_shortcut_is_rejected_by_name() {
        let mut s = Settings::default();
        s.desktop_keys.insert("d1".into(), "Alt+Space".into());
        assert_eq!(s.validate(&desks(2)), Err("Search desktops and Go to Desktop 2 use the same shortcut".to_string()));
    }

    #[test]
    fn two_desktops_with_the_same_custom_key_is_rejected() {
        let mut s = Settings::default();
        s.desktop_keys.insert("d0".into(), "Ctrl+Alt+M".into());
        s.desktop_keys.insert("d1".into(), "Ctrl+Alt+M".into());
        assert!(s.validate(&desks(2)).is_err());
    }

    #[test]
    fn orphaned_keys_are_listed_and_do_not_bind() {
        let mut s = Settings::default();
        s.desktop_keys.insert("gone".into(), "Ctrl+Alt+Q".into());
        assert_eq!(s.orphaned_keys(&desks(2)), vec![("gone".to_string(), "Ctrl+Alt+Q".to_string())]);
        assert!(!s.all_bindings(&desks(2)).iter().any(|b| b.keys == "Ctrl+Alt+Q"));
    }

    #[test]
    fn more_than_nine_desktops_only_first_nine_get_default_keys() {
        let b = Settings::default().all_bindings(&desks(12));
        assert_eq!(b.iter().filter(|x| matches!(x.action, BindingAction::Desktop(_))).count(), 9);
    }

    #[test]
    fn garbage_custom_key_is_reported() {
        let mut s = Settings::default();
        s.desktop_keys.insert("d0".into(), "Ctrl+".into());
        assert!(s.validate(&desks(1)).unwrap_err().starts_with("Go to Desktop 1"));
    }

    #[test]
    fn changed_bindings_lists_only_what_differs() {
        let a = Settings::default();
        let mut b = Settings { next_hotkey: "Ctrl+Alt+N".into(), autostart: true, ..Default::default() };
        b.desktop_keys.insert("d1".into(), "Ctrl+Alt+M".into());
        let mut got = a.changed_bindings(&b, &desks(2));
        got.sort();
        assert_eq!(got, vec!["Go to Desktop 2".to_string(), "Next desktop".to_string()]);
        assert!(a.changed_bindings(&a, &desks(2)).is_empty());
    }

    #[test]
    fn defaults_are_valid() {
        assert_eq!(Settings::default().validate(&desks(9)), Ok(()));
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
