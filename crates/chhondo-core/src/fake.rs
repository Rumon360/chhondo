use crate::{backend::DesktopBackend, model::*};
use std::sync::Mutex;

struct State {
    desktops: Vec<(DesktopId, String)>,
    current: usize,
    windows: Vec<WindowInfo>,
    next: u32,
    listeners: Vec<Box<dyn Fn(DesktopEvent) + Send + Sync>>,
}

/// In-memory backend for tests and UI development.
pub struct FakeBackend(Mutex<State>);

impl FakeBackend {
    pub fn new(n: usize) -> Self {
        let n = n.max(1);
        let desktops = (0..n).map(|i| (DesktopId(format!("fake-{i}")), String::new())).collect();
        Self(Mutex::new(State { desktops, current: 0, windows: vec![], next: n as u32, listeners: vec![] }))
    }

    pub fn add_window(&self, id: WindowId, title: &str, app: &str, on: &DesktopId) {
        let mut s = self.0.lock().unwrap();
        s.windows.push(WindowInfo { id, title: title.into(), app_name: app.into(), desktop: on.clone() });
    }

    fn notify(s: &State) {
        for l in &s.listeners {
            l(DesktopEvent::Changed);
        }
    }
}

impl DesktopBackend for FakeBackend {
    fn capabilities(&self) -> Capabilities {
        Capabilities { can_create: true, can_remove: true, can_move_window: true, can_rename_native: false }
    }

    fn can_reorder(&self) -> bool {
        true
    }

    fn move_desktop(&self, id: &DesktopId, index: usize) -> Result<(), BackendError> {
        let mut s = self.0.lock().unwrap();
        let from = s.desktops.iter().position(|(d, _)| d == id).ok_or(BackendError::NotFound)?;
        let to = index.min(s.desktops.len() - 1);
        let current_id = s.desktops[s.current].0.clone();
        let item = s.desktops.remove(from);
        s.desktops.insert(to, item);
        s.current = s.desktops.iter().position(|(d, _)| *d == current_id).unwrap_or(0);
        Self::notify(&s);
        Ok(())
    }

    fn list_desktops(&self) -> Result<Vec<Desktop>, BackendError> {
        let s = self.0.lock().unwrap();
        Ok(s.desktops
            .iter()
            .enumerate()
            .map(|(i, (id, name))| Desktop { id: id.clone(), index: i, name: name.clone(), is_current: i == s.current })
            .collect())
    }

    fn list_windows(&self) -> Result<Vec<WindowInfo>, BackendError> {
        Ok(self.0.lock().unwrap().windows.clone())
    }

    fn switch(&self, id: &DesktopId) -> Result<(), BackendError> {
        let mut s = self.0.lock().unwrap();
        let i = s.desktops.iter().position(|(d, _)| d == id).ok_or(BackendError::NotFound)?;
        s.current = i;
        Self::notify(&s);
        Ok(())
    }

    fn create(&self) -> Result<DesktopId, BackendError> {
        let mut s = self.0.lock().unwrap();
        let id = DesktopId(format!("fake-{}", s.next));
        s.next += 1;
        s.desktops.push((id.clone(), String::new()));
        Self::notify(&s);
        Ok(id)
    }

    fn remove(&self, id: &DesktopId) -> Result<(), BackendError> {
        let mut s = self.0.lock().unwrap();
        let i = s.desktops.iter().position(|(d, _)| d == id).ok_or(BackendError::NotFound)?;
        if s.desktops.len() == 1 {
            return Err(BackendError::LastDesktop);
        }
        s.desktops.remove(i);
        let fallback = s.desktops[i.saturating_sub(1).min(s.desktops.len() - 1)].0.clone();
        for w in s.windows.iter_mut().filter(|w| &w.desktop == id) {
            w.desktop = fallback.clone();
        }
        if s.current >= i && s.current > 0 {
            s.current -= 1;
        }
        Self::notify(&s);
        Ok(())
    }

    fn move_window(&self, w: WindowId, to: &DesktopId) -> Result<(), BackendError> {
        let mut s = self.0.lock().unwrap();
        if !s.desktops.iter().any(|(d, _)| d == to) {
            return Err(BackendError::NotFound);
        }
        let win = s.windows.iter_mut().find(|x| x.id == w).ok_or(BackendError::NotFound)?;
        win.desktop = to.clone();
        Self::notify(&s);
        Ok(())
    }

    fn subscribe(&self, f: Box<dyn Fn(DesktopEvent) + Send + Sync>) {
        self.0.lock().unwrap().listeners.push(f);
    }
}
