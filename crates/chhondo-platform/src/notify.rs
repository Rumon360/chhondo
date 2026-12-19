//! Last-resort user-visible message when the app cannot start (release builds have no console).

#[cfg(windows)]
pub fn error_box(title: &str, text: &str) {
    use ::windows::{
        core::PCWSTR,
        Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK},
    };
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (t, x) = (wide(title), wide(text));
    unsafe {
        MessageBoxW(None, PCWSTR(x.as_ptr()), PCWSTR(t.as_ptr()), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
pub fn error_box(title: &str, text: &str) {
    eprintln!("{title}: {text}");
}
