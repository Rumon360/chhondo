//! Global hotkeys. Create on the thread that runs the UI event loop (Windows needs its message pump).
use chhondo_core::Shortcut;
use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use std::collections::HashMap;

#[derive(Debug)]
pub enum HotkeyError {
    Os(String),
    UnsupportedKey(String),
}
impl std::fmt::Display for HotkeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Os(m) => write!(f, "{m}"),
            Self::UnsupportedKey(k) => write!(f, "Key \"{k}\" can't be used as a global shortcut"),
        }
    }
}

pub fn to_hotkey(s: &Shortcut) -> Result<HotKey, HotkeyError> {
    let mut m = Modifiers::empty();
    if s.mods.ctrl { m |= Modifiers::CONTROL }
    if s.mods.alt { m |= Modifiers::ALT }
    if s.mods.shift { m |= Modifiers::SHIFT }
    if s.mods.meta { m |= Modifiers::SUPER }
    let code = key_code(&s.key).ok_or_else(|| HotkeyError::UnsupportedKey(s.key.clone()))?;
    Ok(HotKey::new(if m.is_empty() { None } else { Some(m) }, code))
}

fn key_code(k: &str) -> Option<Code> {
    use Code::*;
    const LETTERS: [Code; 26] = [KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ];
    const DIGITS: [Code; 10] = [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
    const FKEYS: [Code; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    let mut cs = k.chars();
    if let (Some(c), None) = (cs.next(), cs.next()) {
        if c.is_ascii_alphabetic() {
            return Some(LETTERS[(c.to_ascii_uppercase() as u8 - b'A') as usize]);
        }
        if c.is_ascii_digit() {
            return Some(DIGITS[(c as u8 - b'0') as usize]);
        }
    }
    if let Some(n) = k.strip_prefix('F').and_then(|n| n.parse::<usize>().ok()) {
        return FKEYS.get(n.wrapping_sub(1)).copied();
    }
    Some(match k {
        "Space" => Space,
        "Tab" => Tab,
        "Enter" => Enter,
        "Escape" => Escape,
        "Left" => ArrowLeft,
        "Right" => ArrowRight,
        "Up" => ArrowUp,
        "Down" => ArrowDown,
        "Backspace" => Backspace,
        "Delete" => Delete,
        "Home" => Home,
        "End" => End,
        "PageUp" => PageUp,
        "PageDown" => PageDown,
        _ => return None,
    })
}

pub struct HotkeyManager<A: Clone> {
    mgr: GlobalHotKeyManager,
    actions: HashMap<u32, A>,
    keys: Vec<HotKey>,
}

impl<A: Clone> HotkeyManager<A> {
    pub fn new() -> Result<Self, HotkeyError> {
        Ok(Self { mgr: GlobalHotKeyManager::new().map_err(|e| HotkeyError::Os(e.to_string()))?, actions: HashMap::new(), keys: vec![] })
    }

    /// An already-taken key returns `Err`; previously registered keys stay active.
    pub fn register(&mut self, s: &Shortcut, action: A) -> Result<(), HotkeyError> {
        let hk = to_hotkey(s)?;
        self.mgr.register(hk).map_err(|e| HotkeyError::Os(format!("Shortcut is already in use ({e})")))?;
        self.actions.insert(hk.id(), action);
        self.keys.push(hk);
        Ok(())
    }

    pub fn unregister_all(&mut self) {
        for k in self.keys.drain(..) {
            let _ = self.mgr.unregister(k);
        }
        self.actions.clear();
    }

    /// Calls `f` on a background thread for every press. Blocks on the OS event queue, no polling.
    pub fn spawn_listener(&self, f: impl Fn(A) + Send + 'static)
    where
        A: Send + 'static,
    {
        let actions = self.actions.clone();
        std::thread::spawn(move || {
            while let Ok(ev) = GlobalHotKeyEvent::receiver().recv() {
                if ev.state == HotKeyState::Pressed {
                    if let Some(a) = actions.get(&ev.id) {
                        f(a.clone());
                    }
                }
            }
        });
    }

    /// Non-blocking: next pressed action, if any.
    pub fn poll(&self) -> Option<A> {
        while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
            if ev.state == HotKeyState::Pressed {
                if let Some(a) = self.actions.get(&ev.id) {
                    return Some(a.clone());
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sc(s: &str) -> Shortcut {
        Shortcut::parse(s).unwrap()
    }

    #[test]
    fn register_conflicting_hotkey_returns_err_and_keeps_first() {
        let mut m = HotkeyManager::<&str>::new().unwrap();
        m.register(&sc("Ctrl+Alt+Shift+F11"), "first").unwrap();
        assert!(m.register(&sc("Ctrl+Alt+Shift+F11"), "second").is_err());
        assert_eq!(m.actions.len(), 1);
        m.unregister_all();
    }

    #[test]
    fn all_default_keys_map_to_codes() {
        for s in ["Alt+Space", "Ctrl+Alt+Tab", "Ctrl+Alt+1", "Ctrl+Alt+9", "Ctrl+Alt+Right", "Ctrl+Alt+Left"] {
            assert!(to_hotkey(&sc(s)).is_ok(), "{s}");
        }
    }
}
