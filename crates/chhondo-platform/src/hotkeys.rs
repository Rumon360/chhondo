//! Global hotkeys. Create on the thread that runs the UI event loop (Windows needs its message pump).
use chhondo_core::Shortcut;
use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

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
    if s.mods.meta { m |= Modifiers::META }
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

type Actions<A> = Arc<Mutex<HashMap<u32, A>>>;

pub struct HotkeyManager<A: Clone + Send + 'static> {
    mgr: GlobalHotKeyManager,
    actions: Actions<A>,
    keys: Vec<HotKey>,
    listening: bool,
}

impl<A: Clone + Send + 'static> HotkeyManager<A> {
    pub fn new() -> Result<Self, HotkeyError> {
        Ok(Self {
            mgr: GlobalHotKeyManager::new().map_err(|e| HotkeyError::Os(e.to_string()))?,
            actions: Arc::default(),
            keys: vec![],
            listening: false,
        })
    }

    /// An already-taken key returns `Err`; previously registered keys stay active.
    pub fn register(&mut self, s: &Shortcut, action: A) -> Result<(), HotkeyError> {
        let hk = to_hotkey(s)?;
        // The OS reason is technical; say which keys are taken instead.
        self.mgr.register(hk).map_err(|_| HotkeyError::Os(format!("{s} is already used by another app")))?;
        self.actions.lock().unwrap().insert(hk.id(), action);
        self.keys.push(hk);
        Ok(())
    }

    pub fn unregister_all(&mut self) {
        for k in self.keys.drain(..) {
            let _ = self.mgr.unregister(k);
        }
        self.actions.lock().unwrap().clear();
    }

    /// Calls `f` on a background thread for every press (blocks on the OS queue, no polling).
    /// Started once; later registrations are picked up automatically.
    pub fn spawn_listener(&mut self, f: impl Fn(A) + Send + 'static) {
        if self.listening {
            return;
        }
        self.listening = true;
        let actions = self.actions.clone();
        std::thread::spawn(move || {
            while let Ok(ev) = GlobalHotKeyEvent::receiver().recv() {
                if ev.state == HotKeyState::Pressed {
                    let a = actions.lock().unwrap().get(&ev.id).cloned();
                    if let Some(a) = a {
                        f(a);
                    }
                }
            }
        });
    }

    #[cfg(test)]
    fn registered(&self) -> usize {
        self.actions.lock().unwrap().len()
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
        let mut m = HotkeyManager::<&'static str>::new().unwrap();
        m.register(&sc("Ctrl+Alt+Shift+F11"), "first").unwrap();
        assert!(m.register(&sc("Ctrl+Alt+Shift+F11"), "second").is_err());
        assert_eq!(m.registered(), 1);
        m.unregister_all();
        assert_eq!(m.registered(), 0);
        // freed keys can be registered again
        m.register(&sc("Ctrl+Alt+Shift+F11"), "again").unwrap();
        m.unregister_all();
    }

    #[test]
    fn all_default_keys_map_to_codes() {
        for s in ["Alt+Space", "Ctrl+Alt+O", "Ctrl+Alt+1", "Ctrl+Alt+9", "Ctrl+Alt+Right", "Ctrl+Alt+Left"] {
            assert!(to_hotkey(&sc(s)).is_ok(), "{s}");
        }
    }
}
