//! Windows 11 virtual desktops via the `winvd` crate (private shell COM interfaces).
mod window_enum;

use ::windows::{core::GUID, Win32::Foundation::HWND};
use chhondo_core::*;
use std::sync::{Arc, Mutex};

type Listeners = Arc<Mutex<Vec<Box<dyn Fn(DesktopEvent) + Send + Sync>>>>;

pub struct WindowsBackend {
    listeners: Listeners,
    _events: Mutex<Option<winvd::DesktopEventThread>>,
}

fn os<E: std::fmt::Debug>(e: E) -> BackendError {
    BackendError::Os(format!("Windows refused the request ({e:?})"))
}

fn guid_to_id(g: GUID) -> DesktopId {
    DesktopId(format!("{:032x}", g.to_u128()))
}

fn id_to_guid(id: &DesktopId) -> Result<GUID, BackendError> {
    u128::from_str_radix(&id.0, 16).map(GUID::from_u128).map_err(|_| BackendError::NotFound)
}

impl WindowsBackend {
    /// Fails if the private desktop interfaces don't match this Windows build.
    pub fn new() -> Result<Self, BackendError> {
        winvd::get_desktop_count().map_err(|e| {
            BackendError::Os(format!("This Windows build isn't supported yet ({e:?})"))
        })?;
        Ok(Self { listeners: Arc::default(), _events: Mutex::new(None) })
    }

    fn require(&self, id: &DesktopId) -> Result<GUID, BackendError> {
        let g = id_to_guid(id)?;
        let exists = winvd::get_desktops().map_err(os)?.iter().any(|d| d.get_id().map(|x| x == g).unwrap_or(false));
        if exists { Ok(g) } else { Err(BackendError::NotFound) }
    }
}

impl DesktopBackend for WindowsBackend {
    fn capabilities(&self) -> Capabilities {
        Capabilities { can_create: true, can_remove: true, can_move_window: true, can_rename_native: true }
    }

    fn list_desktops(&self) -> Result<Vec<Desktop>, BackendError> {
        let current = winvd::get_current_desktop().and_then(|d| d.get_id()).map_err(os)?;
        winvd::get_desktops()
            .map_err(os)?
            .into_iter()
            .enumerate()
            .map(|(i, d)| {
                let id = d.get_id().map_err(os)?;
                Ok(Desktop { id: guid_to_id(id), index: i, name: d.get_name().unwrap_or_default(), is_current: id == current })
            })
            .collect()
    }

    fn list_windows(&self) -> Result<Vec<WindowInfo>, BackendError> {
        Ok(window_enum::enumerate()
            .into_iter()
            .filter_map(|w| {
                let d = winvd::get_desktop_by_window(w.hwnd).ok()?.get_id().ok()?;
                Some(WindowInfo { id: WindowId(w.hwnd.0 as usize as u64), title: w.title, app_name: w.app_name, desktop: guid_to_id(d) })
            })
            .collect())
    }

    fn switch(&self, id: &DesktopId) -> Result<(), BackendError> {
        winvd::switch_desktop(self.require(id)?).map_err(os)
    }

    fn create(&self) -> Result<DesktopId, BackendError> {
        Ok(guid_to_id(winvd::create_desktop().and_then(|d| d.get_id()).map_err(os)?))
    }

    fn remove(&self, id: &DesktopId) -> Result<(), BackendError> {
        let g = self.require(id)?;
        let all = winvd::get_desktops().map_err(os)?;
        if all.len() <= 1 {
            return Err(BackendError::LastDesktop);
        }
        let pos = all.iter().position(|d| d.get_id().map(|x| x == g).unwrap_or(false)).ok_or(BackendError::NotFound)?;
        let fallback = all[if pos == 0 { 1 } else { pos - 1 }].get_id().map_err(os)?;
        winvd::remove_desktop(g, fallback).map_err(os)
    }

    fn move_window(&self, w: WindowId, to: &DesktopId) -> Result<(), BackendError> {
        let g = self.require(to)?;
        let hwnd = HWND(w.0 as usize as isize as *mut _);
        winvd::move_window_to_desktop(g, &hwnd).map_err(os)
    }

    fn can_reorder(&self) -> bool {
        true
    }

    fn move_desktop(&self, id: &DesktopId, index: usize) -> Result<(), BackendError> {
        let g = self.require(id)?;
        winvd::move_desktop(g, index as u32).map_err(os)
    }

    fn rename(&self, id: &DesktopId, name: &str) -> Result<(), BackendError> {
        winvd::get_desktop(self.require(id)?).set_name(name).map_err(os)
    }

    fn subscribe(&self, f: Box<dyn Fn(DesktopEvent) + Send + Sync>) {
        self.listeners.lock().unwrap().push(f);
        let mut events = self._events.lock().unwrap();
        if events.is_none() {
            let (tx, rx) = std::sync::mpsc::channel::<winvd::DesktopEvent>();
            if let Ok(thread) = winvd::listen_desktop_events(tx) {
                *events = Some(thread);
                let listeners = self.listeners.clone();
                std::thread::spawn(move || {
                    for _ in rx {
                        for l in listeners.lock().unwrap().iter() {
                            l(DesktopEvent::Changed);
                        }
                    }
                });
            }
        }
    }
}
