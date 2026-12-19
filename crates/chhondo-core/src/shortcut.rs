#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

/// A parsed shortcut such as `Ctrl+Alt+1`. `key` is normalized: single chars upper-case, names title-case.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub mods: Mods,
    pub key: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ShortcutError {
    Empty,
    NoKey,
    MultipleKeys,
    UnknownKey(String),
}

impl std::fmt::Display for ShortcutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "Enter a shortcut"),
            Self::NoKey => write!(f, "Add a key, not just modifiers"),
            Self::MultipleKeys => write!(f, "Use one key plus modifiers"),
            Self::UnknownKey(k) => write!(f, "Unknown key \"{k}\""),
        }
    }
}

const NAMED: &[&str] = &[
    "Space", "Tab", "Enter", "Escape", "Left", "Right", "Up", "Down", "Backspace", "Delete", "Home", "End",
    "PageUp", "PageDown",
];

impl Shortcut {
    pub fn parse(s: &str) -> Result<Shortcut, ShortcutError> {
        if s.trim().is_empty() {
            return Err(ShortcutError::Empty);
        }
        let mut mods = Mods { ctrl: false, alt: false, shift: false, meta: false };
        let mut key: Option<String> = None;
        for part in s.split('+').map(str::trim) {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => mods.ctrl = true,
                "alt" | "option" | "opt" => mods.alt = true,
                "shift" => mods.shift = true,
                "super" | "win" | "cmd" | "command" | "meta" => mods.meta = true,
                _ => {
                    if key.is_some() {
                        return Err(ShortcutError::MultipleKeys);
                    }
                    key = Some(normalize_key(part)?);
                }
            }
        }
        Ok(Shortcut { mods, key: key.ok_or(ShortcutError::NoKey)? })
    }
}

fn normalize_key(k: &str) -> Result<String, ShortcutError> {
    let mut chars = k.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_alphanumeric() {
            return Ok(c.to_ascii_uppercase().to_string());
        }
    }
    if let Some(n) = NAMED.iter().find(|n| n.eq_ignore_ascii_case(k)) {
        return Ok((*n).to_string());
    }
    // F1..F24
    if let Some(num) = k.strip_prefix(['F', 'f']).and_then(|n| n.parse::<u8>().ok()) {
        if (1..=24).contains(&num) {
            return Ok(format!("F{num}"));
        }
    }
    Err(ShortcutError::UnknownKey(k.to_string()))
}

/// Index pairs `(i, j)`, `i < j`, of shortcuts that are identical.
pub fn find_conflicts(list: &[Shortcut]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    for i in 0..list.len() {
        for j in i + 1..list.len() {
            if list[i] == list[j] {
                out.push((i, j));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_parse_ctrl_alt_1() {
        let s = Shortcut::parse("ctrl + Alt+1").unwrap();
        assert!(s.mods.ctrl && s.mods.alt && !s.mods.shift && !s.mods.meta);
        assert_eq!(s.key, "1");
    }

    #[test]
    fn shortcut_parse_rejects_garbage() {
        assert_eq!(Shortcut::parse(""), Err(ShortcutError::Empty));
        assert_eq!(Shortcut::parse("Ctrl+"), Err(ShortcutError::UnknownKey("".into())));
        assert_eq!(Shortcut::parse("Ctrl+Alt"), Err(ShortcutError::NoKey));
        assert_eq!(Shortcut::parse("A+B"), Err(ShortcutError::MultipleKeys));
        assert!(matches!(Shortcut::parse("Ctrl+Banana"), Err(ShortcutError::UnknownKey(_))));
    }

    #[test]
    fn shortcut_parse_named_and_function_keys() {
        assert_eq!(Shortcut::parse("alt+space").unwrap().key, "Space");
        assert_eq!(Shortcut::parse("Ctrl+f12").unwrap().key, "F12");
    }

    #[test]
    fn conflicts_detects_duplicates() {
        let l: Vec<_> = ["Ctrl+1", "Ctrl+2", "ctrl+1"].iter().map(|s| Shortcut::parse(s).unwrap()).collect();
        assert_eq!(find_conflicts(&l), vec![(0, 2)]);
    }
}

impl std::fmt::Display for Shortcut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let m = &self.mods;
        for (on, name) in [(m.ctrl, "Ctrl"), (m.alt, "Alt"), (m.shift, "Shift"), (m.meta, "Super")] {
            if on {
                write!(f, "{name}+")?;
            }
        }
        write!(f, "{}", self.key)
    }
}

/// Builds a shortcut from a GPUI-style key name (`"space"`, `"1"`, `"f5"`, `"pageup"`) and modifiers.
/// Returns `None` for keys that can't be shortcuts or when a plain key has no modifier (it would
/// steal normal typing system-wide); function keys may stand alone.
pub fn from_key_event(key: &str, ctrl: bool, alt: bool, shift: bool, meta: bool) -> Option<Shortcut> {
    let name = match key {
        "pageup" => "PageUp".to_string(),
        "pagedown" => "PageDown".to_string(),
        k => k.to_string(),
    };
    let key = normalize_key(&name).ok()?;
    let is_fkey = key.len() > 1 && key.starts_with('F') && key[1..].chars().all(|c| c.is_ascii_digit());
    if !(ctrl || alt || shift || meta) && !is_fkey {
        return None;
    }
    Some(Shortcut { mods: Mods { ctrl, alt, shift, meta }, key })
}

#[cfg(test)]
mod display_tests {
    use super::*;

    #[test]
    fn display_round_trips_through_parse() {
        for s in ["Ctrl+Alt+1", "Alt+Space", "Ctrl+Shift+F5", "Super+Left"] {
            assert_eq!(Shortcut::parse(s).unwrap().to_string(), s);
        }
    }

    #[test]
    fn from_key_event_requires_a_modifier_except_function_keys() {
        assert_eq!(from_key_event("a", false, false, false, false), None);
        assert_eq!(from_key_event("f5", false, false, false, false).unwrap().to_string(), "F5");
        assert_eq!(from_key_event("space", false, true, false, false).unwrap().to_string(), "Alt+Space");
        assert_eq!(from_key_event("pageup", true, false, false, false).unwrap().to_string(), "Ctrl+PageUp");
        assert_eq!(from_key_event("é", true, false, false, false), None);
    }
}
