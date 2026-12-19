use crate::{model::DesktopId, paths::{atomic_write, read_toml}};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

const FILE: &str = "names.toml";

/// User-chosen desktop names, keyed by desktop ID.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Names {
    #[serde(default)]
    names: BTreeMap<String, String>,
}

impl Names {
    fn path(dir: &Path) -> PathBuf {
        dir.join(FILE)
    }
    pub fn load(dir: &Path) -> Names {
        read_toml(&Self::path(dir)).unwrap_or_default()
    }
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        atomic_write(&Self::path(dir), &text)
    }
    pub fn get(&self, id: &DesktopId) -> Option<&str> {
        self.names.get(&id.0).map(String::as_str).filter(|s| !s.is_empty())
    }
    /// An empty/whitespace name clears the entry.
    pub fn set(&mut self, id: DesktopId, name: String) {
        let name = name.trim().to_string();
        if name.is_empty() {
            self.names.remove(&id.0);
        } else {
            self.names.insert(id.0, name);
        }
    }
    pub fn remove(&mut self, id: &DesktopId) {
        self.names.remove(&id.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_set_get_round_trip() {
        let d = std::env::temp_dir().join(format!("chhondo-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut n = Names::default();
        n.set(DesktopId("a".into()), "  Mail  ".into());
        n.save(&d).unwrap();
        let loaded = Names::load(&d);
        assert_eq!(loaded.get(&DesktopId("a".into())), Some("Mail"));
    }

    #[test]
    fn blank_name_clears_entry() {
        let mut n = Names::default();
        n.set(DesktopId("a".into()), "X".into());
        n.set(DesktopId("a".into()), "   ".into());
        assert_eq!(n.get(&DesktopId("a".into())), None);
    }
}
