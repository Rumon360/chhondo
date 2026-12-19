//! What the UI talks to: the OS backend plus the user's saved desktop names.
use crate::{commands::Command, model::*, names::Names, DesktopBackend};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub desktops: Vec<Desktop>,
    pub windows: Vec<WindowInfo>,
}

pub struct Service {
    backend: Arc<dyn DesktopBackend>,
    names: Mutex<Names>,
    dir: PathBuf,
}

impl Service {
    pub fn new(backend: Arc<dyn DesktopBackend>, dir: PathBuf) -> Self {
        let names = Names::load(&dir);
        Self { backend, names: Mutex::new(names), dir }
    }

    pub fn capabilities(&self) -> Capabilities {
        self.backend.capabilities()
    }

    pub fn backend(&self) -> &Arc<dyn DesktopBackend> {
        &self.backend
    }

    /// Fresh view of the world. Saved names win over the OS's own.
    pub fn snapshot(&self) -> Result<Snapshot, BackendError> {
        let names = self.names.lock().unwrap();
        let mut desktops = self.backend.list_desktops()?;
        for d in &mut desktops {
            if let Some(n) = names.get(&d.id) {
                d.name = n.to_string();
            }
        }
        // A window list failure shouldn't hide the desktops themselves.
        let windows = self.backend.list_windows().unwrap_or_default();
        Ok(Snapshot { desktops, windows })
    }

    pub fn rename(&self, id: &DesktopId, name: &str) -> Result<(), String> {
        {
            let mut names = self.names.lock().unwrap();
            names.set(id.clone(), name.to_string());
            names.save(&self.dir).map_err(|_| "Couldn't save the name".to_string())?;
        }
        if self.backend.capabilities().can_rename_native {
            let _ = self.backend.rename(id, name.trim());
        }
        Ok(())
    }

    /// Runs a command. `Err` is a message fit to show the user as-is.
    pub fn execute(&self, cmd: &Command) -> Result<(), String> {
        let msg = |e: BackendError| e.to_string();
        match cmd {
            Command::SwitchTo(id) => self.backend.switch(id).map_err(msg),
            Command::Next | Command::Prev => {
                let ds = self.backend.list_desktops().map_err(msg)?;
                if ds.is_empty() {
                    return Err("No desktops found".into());
                }
                let cur = ds.iter().position(|d| d.is_current).unwrap_or(0);
                let n = ds.len();
                let to = if matches!(cmd, Command::Next) { (cur + 1) % n } else { (cur + n - 1) % n };
                self.backend.switch(&ds[to].id).map_err(msg)
            }
            Command::Create => {
                let id = self.backend.create().map_err(msg)?;
                self.backend.switch(&id).map_err(msg)
            }
            Command::Remove(id) => {
                self.backend.remove(id).map_err(msg)?;
                let mut names = self.names.lock().unwrap();
                names.remove(id);
                let _ = names.save(&self.dir);
                Ok(())
            }
            Command::MoveWindowTo(w, to) => self.backend.move_window(*w, to).map_err(msg),
            // UI-only commands.
            Command::Rename(_) | Command::OpenOverview | Command::OpenSettings => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FakeBackend;

    fn svc(n: usize, tag: &str) -> (Service, Arc<FakeBackend>) {
        let dir = std::env::temp_dir().join(format!("chhondo-svc-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fake = Arc::new(FakeBackend::new(n));
        (Service::new(fake.clone(), dir), fake)
    }

    #[test]
    fn overview_model_refreshes_after_external_create() {
        let (s, fake) = svc(2, "ext");
        assert_eq!(s.snapshot().unwrap().desktops.len(), 2);
        fake.create().unwrap(); // created outside Chhondo
        assert_eq!(s.snapshot().unwrap().desktops.len(), 3);
    }

    #[test]
    fn delete_last_desktop_yields_message_not_error() {
        let (s, _) = svc(1, "last");
        let id = s.snapshot().unwrap().desktops[0].id.clone();
        assert_eq!(s.execute(&Command::Remove(id)), Err("Can't delete the only desktop".to_string()));
    }

    #[test]
    fn stale_desktop_id_gives_friendly_message() {
        let (s, _) = svc(2, "stale");
        let r = s.execute(&Command::SwitchTo(DesktopId("gone".into())));
        assert_eq!(r, Err("That desktop no longer exists".to_string()));
    }

    #[test]
    fn next_and_prev_wrap_around() {
        let (s, _) = svc(3, "wrap");
        s.execute(&Command::Prev).unwrap();
        assert_eq!(s.snapshot().unwrap().desktops.iter().position(|d| d.is_current), Some(2));
        s.execute(&Command::Next).unwrap();
        assert_eq!(s.snapshot().unwrap().desktops.iter().position(|d| d.is_current), Some(0));
    }

    #[test]
    fn rename_persists_and_overrides_os_name() {
        let (s, fake) = svc(2, "ren");
        let id = s.snapshot().unwrap().desktops[1].id.clone();
        s.rename(&id, "  Mail ").unwrap();
        assert_eq!(s.snapshot().unwrap().desktops[1].name, "Mail");
        let again = Service::new(fake, s.dir.clone());
        assert_eq!(again.snapshot().unwrap().desktops[1].name, "Mail");
    }

    #[test]
    fn removing_desktop_forgets_its_name() {
        let (s, _) = svc(2, "forget");
        let id = s.snapshot().unwrap().desktops[1].id.clone();
        s.rename(&id, "Temp").unwrap();
        s.execute(&Command::Remove(id.clone())).unwrap();
        assert!(s.names.lock().unwrap().get(&id).is_none());
    }
}

#[cfg(test)]
mod empty_tests {
    use super::*;

    /// A backend that reports no desktops (e.g. an OS call that came back empty).
    struct Empty;
    impl DesktopBackend for Empty {
        fn capabilities(&self) -> Capabilities {
            Capabilities { can_create: false, can_remove: false, can_move_window: false, can_rename_native: false }
        }
        fn list_desktops(&self) -> Result<Vec<Desktop>, BackendError> { Ok(vec![]) }
        fn list_windows(&self) -> Result<Vec<WindowInfo>, BackendError> { Ok(vec![]) }
        fn switch(&self, _: &DesktopId) -> Result<(), BackendError> { Err(BackendError::NotFound) }
        fn create(&self) -> Result<DesktopId, BackendError> { Err(BackendError::Unsupported("x")) }
        fn remove(&self, _: &DesktopId) -> Result<(), BackendError> { Err(BackendError::NotFound) }
        fn move_window(&self, _: WindowId, _: &DesktopId) -> Result<(), BackendError> { Err(BackendError::NotFound) }
        fn subscribe(&self, _: Box<dyn Fn(DesktopEvent) + Send + Sync>) {}
    }

    #[test]
    fn next_and_prev_with_no_desktops_return_error_not_panic() {
        let s = Service::new(Arc::new(Empty), std::env::temp_dir().join("chhondo-empty"));
        assert!(s.execute(&Command::Next).is_err());
        assert!(s.execute(&Command::Prev).is_err());
    }
}
