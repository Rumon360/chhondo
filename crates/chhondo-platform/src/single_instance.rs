//! Only one Chhondo may own the global shortcuts. A second launch must not fight the first.

/// True if this process is the only Chhondo. The lock lives until the process exits.
#[cfg(windows)]
pub fn acquire() -> bool {
    use ::windows::{
        core::w,
        Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        Win32::System::Threading::CreateMutexW,
    };
    unsafe {
        match CreateMutexW(None, true, w!("Local\\Chhondo.SingleInstance")) {
            // Deliberately never closed: the OS releases it when we exit.
            Ok(_) => GetLastError() != ERROR_ALREADY_EXISTS,
            // If we cannot tell, do not lock the user out.
            Err(_) => true,
        }
    }
}

#[cfg(not(windows))]
pub fn acquire() -> bool {
    use std::os::unix::io::AsRawFd;
    let path = std::env::temp_dir().join("chhondo.lock");
    let Ok(file) = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(path) else {
        return true;
    };
    #[cfg(target_os = "macos")]
    {
        let ok = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
        std::mem::forget(file);
        return ok;
    }
    #[allow(unreachable_code)]
    {
        let _ = file.as_raw_fd();
        true
    }
}

/// Ask the running copy to show its Settings window.
#[cfg(windows)]
pub fn signal_existing() {
    use ::windows::{core::w, Win32::System::Threading::{CreateEventW, SetEvent}};
    unsafe {
        if let Ok(h) = CreateEventW(None, false, false, w!("Local\\Chhondo.Show")) {
            let _ = SetEvent(h);
        }
    }
}

/// Runs `f` each time another launch calls `signal_existing`.
#[cfg(windows)]
pub fn on_second_launch(f: impl Fn() + Send + 'static) {
    use ::windows::{
        core::w,
        Win32::Foundation::WAIT_OBJECT_0,
        Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE},
    };
    std::thread::spawn(move || unsafe {
        let Ok(h) = CreateEventW(None, false, false, w!("Local\\Chhondo.Show")) else { return };
        while WaitForSingleObject(h, INFINITE) == WAIT_OBJECT_0 {
            f();
        }
    });
}

#[cfg(not(windows))]
pub fn signal_existing() {}

#[cfg(not(windows))]
pub fn on_second_launch(_f: impl Fn() + Send + 'static) {}
