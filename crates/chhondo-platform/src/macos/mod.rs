//! macOS Spaces. UNVERIFIED: type-checked by cross-compiling, never run on a Mac by the author.
//!
//! What macOS allows without disabling System Integrity Protection:
//! - listing Spaces and which window is on which: private SkyLight calls (read-only), may break on new macOS versions;
//! - switching: posting the system "Switch to Desktop N" shortcut (Ctrl+N). Needs Accessibility permission and the
//!   shortcuts enabled in System Settings > Keyboard > Keyboard Shortcuts > Mission Control. Desktops 1–9 only.
//! Creating, deleting and moving windows between Spaces are not possible without SIP/Dock injection, so those
//! capabilities are reported as `false` and the UI hides them.
mod skylight;

use chhondo_core::*;
use core_foundation::{
    array::CFArray,
    base::{CFType, TCFType},
    dictionary::CFDictionary,
    number::CFNumber,
    string::CFString,
};
use core_graphics::{
    event::{CGEvent, CGEventFlags, CGEventTapLocation},
    event_source::{CGEventSource, CGEventSourceStateID},
    window::{kCGNullWindowID, kCGWindowListOptionAll, CGWindowListCopyWindowInfo},
};
use skylight::SkyLight;
use std::sync::Mutex;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

pub struct MacBackend {
    sl: SkyLight,
    listeners: Mutex<Vec<Box<dyn Fn(DesktopEvent) + Send + Sync>>>,
}

/// ANSI key codes for the digits 1–9 (not contiguous).
const DIGIT_KEYCODES: [u16; 9] = [18, 19, 20, 21, 23, 22, 26, 28, 25];

impl MacBackend {
    pub fn new() -> Result<Self, BackendError> {
        let sl = SkyLight::load().ok_or_else(|| BackendError::Os("This macOS version isn't supported yet".into()))?;
        let layout = sl.layout().ok_or_else(|| BackendError::Os("Couldn't read your Spaces".into()))?;
        if layout.spaces.is_empty() {
            return Err(BackendError::Os("No desktops found; this macOS version may not be supported".into()));
        }
        Ok(Self { sl, listeners: Mutex::new(vec![]) })
    }

    fn post_ctrl_key(code: u16) -> Result<(), BackendError> {
        let src = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
            .map_err(|_| BackendError::Os("Couldn't send keyboard input".into()))?;
        for down in [true, false] {
            let ev = CGEvent::new_keyboard_event(src.clone(), code, down)
                .map_err(|_| BackendError::Os("Couldn't send keyboard input".into()))?;
            ev.set_flags(CGEventFlags::CGEventFlagControl);
            ev.post(CGEventTapLocation::HID);
        }
        Ok(())
    }
}

impl DesktopBackend for MacBackend {
    fn capabilities(&self) -> Capabilities {
        Capabilities { can_create: false, can_remove: false, can_move_window: false, can_rename_native: false }
    }

    fn list_desktops(&self) -> Result<Vec<Desktop>, BackendError> {
        let l = self.sl.layout().ok_or_else(|| BackendError::Os("Couldn't read your Spaces".into()))?;
        Ok(l.spaces
            .iter()
            .enumerate()
            .map(|(i, s)| Desktop { id: DesktopId(s.uuid.clone()), index: i, name: String::new(), is_current: s.id == l.current })
            .collect())
    }

    fn list_windows(&self) -> Result<Vec<WindowInfo>, BackendError> {
        let layout = self.sl.layout().ok_or_else(|| BackendError::Os("Couldn't read your Spaces".into()))?;
        let raw = unsafe { CGWindowListCopyWindowInfo(kCGWindowListOptionAll, kCGNullWindowID) };
        if raw.is_null() {
            return Ok(vec![]);
        }
        let list: CFArray<CFType> = unsafe { CFArray::wrap_under_create_rule(raw as _) };
        let mut found: Vec<(u32, String, String)> = vec![];
        for item in list.iter() {
            let Some(d) = item.downcast::<CFDictionary>() else { continue };
            let get = |k: &str| {
                let key = CFString::new(k);
                d.find(key.as_concrete_TypeRef() as *const _).map(|p| unsafe { CFType::wrap_under_get_rule(*p as *const _) })
            };
            // Layer 0 = normal application windows.
            if get("kCGWindowLayer").and_then(|v| v.downcast::<CFNumber>()).and_then(|n| n.to_i32()) != Some(0) {
                continue;
            }
            let Some(id) = get("kCGWindowNumber").and_then(|v| v.downcast::<CFNumber>()).and_then(|n| n.to_i64()) else { continue };
            let app = get("kCGWindowOwnerName").and_then(|v| v.downcast::<CFString>()).map(|s| s.to_string()).unwrap_or_default();
            let title = get("kCGWindowName").and_then(|v| v.downcast::<CFString>()).map(|s| s.to_string()).unwrap_or_default();
            if title.is_empty() && app.is_empty() {
                continue;
            }
            found.push((id as u32, title, app));
        }
        let ids: Vec<u32> = found.iter().map(|f| f.0).collect();
        let spaces = self.sl.spaces_for_windows(&ids);
        Ok(found
            .into_iter()
            .zip(spaces)
            .filter_map(|((id, title, app), space)| {
                let uuid = layout.spaces.iter().find(|s| Some(s.id) == space)?.uuid.clone();
                // Titles are empty without the Screen Recording permission; the app name stands in.
                Some(WindowInfo { id: WindowId(id as u64), title, app_name: app, desktop: DesktopId(uuid) })
            })
            .collect())
    }

    fn switch(&self, id: &DesktopId) -> Result<(), BackendError> {
        let l = self.sl.layout().ok_or_else(|| BackendError::Os("Couldn't read your Spaces".into()))?;
        let target = l.spaces.iter().position(|s| s.uuid == id.0).ok_or(BackendError::NotFound)?;
        if !unsafe { AXIsProcessTrusted() } {
            return Err(BackendError::Os("Allow Chhondo in System Settings > Privacy & Security > Accessibility".into()));
        }
        let code = *DIGIT_KEYCODES.get(target).ok_or(BackendError::Unsupported("Switching beyond desktop 9"))?;
        Self::post_ctrl_key(code)?;
        let ls = self.listeners.lock().unwrap();
        for l in ls.iter() {
            l(DesktopEvent::Changed);
        }
        Ok(())
    }

    fn create(&self) -> Result<DesktopId, BackendError> {
        Err(BackendError::Unsupported("Creating desktops"))
    }

    fn remove(&self, _id: &DesktopId) -> Result<(), BackendError> {
        Err(BackendError::Unsupported("Deleting desktops"))
    }

    fn move_window(&self, _w: WindowId, _to: &DesktopId) -> Result<(), BackendError> {
        Err(BackendError::Unsupported("Moving windows between desktops"))
    }

    /// macOS gives no change notifications here; views re-read when opened.
    fn subscribe(&self, f: Box<dyn Fn(DesktopEvent) + Send + Sync>) {
        self.listeners.lock().unwrap().push(f);
    }
}
