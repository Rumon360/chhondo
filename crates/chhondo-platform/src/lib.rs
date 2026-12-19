//! OS integration. Each platform lives in its own module; the rest of the app only sees `DesktopBackend`.
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(windows)]
pub mod windows;

use chhondo_core::DesktopBackend;

/// The backend for the OS we are running on.
pub fn default_backend() -> Result<Box<dyn DesktopBackend>, chhondo_core::BackendError> {
    #[cfg(windows)]
    {
        Ok(Box::new(windows::WindowsBackend::new()?))
    }
    #[cfg(target_os = "macos")]
    {
        Ok(Box::new(macos::MacBackend::new()?))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Err(chhondo_core::BackendError::Unsupported("This operating system"))
    }
}

pub mod autostart;
pub mod hotkeys;
pub mod notify;
pub mod processes;
pub mod single_instance;
pub mod tray;
