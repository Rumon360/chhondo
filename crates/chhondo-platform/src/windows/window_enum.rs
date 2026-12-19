//! Enumerates real application windows (what Alt+Tab would show), on any virtual desktop.
use ::windows::{
    core::PWSTR,
    Win32::{
        Foundation::{BOOL, CloseHandle, HWND, LPARAM, MAX_PATH},
        Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
        System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION},
        UI::WindowsAndMessaging::*,
    },
};

pub struct RawWindow {
    pub hwnd: HWND,
    pub title: String,
    pub app_name: String,
}

pub fn enumerate() -> Vec<RawWindow> {
    let mut out: Vec<RawWindow> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(callback), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<RawWindow>);
    if let Some(w) = inspect(hwnd) {
        out.push(w);
    }
    BOOL(1)
}

unsafe fn inspect(hwnd: HWND) -> Option<RawWindow> {
    // Windows on other virtual desktops are not "visible" per IsWindowVisible only when cloaked
    // by the shell (value 2); that is fine, those are exactly the ones we want.
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    if style & WS_VISIBLE.0 == 0 && !is_shell_cloaked(hwnd) {
        return None;
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if ex & WS_EX_TOOLWINDOW.0 != 0 || ex & WS_EX_NOACTIVATE.0 != 0 {
        return None;
    }
    if GetWindow(hwnd, GW_OWNER).map(|o| !o.is_invalid()).unwrap_or(false) {
        return None;
    }
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
    // 0 = not cloaked, 2 = cloaked by the shell because it is on another desktop.
    if cloaked != 0 && cloaked != 2 {
        return None;
    }
    let len = GetWindowTextLengthW(hwnd);
    if len == 0 {
        return None;
    }
    let mut buf = vec![0u16; len as usize + 1];
    let n = GetWindowTextW(hwnd, &mut buf);
    let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    if title.trim().is_empty() {
        return None;
    }
    Some(RawWindow { hwnd, title, app_name: app_name(hwnd) })
}

unsafe fn is_shell_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
    cloaked == 2
}

unsafe fn app_name(hwnd: HWND) -> String {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
    let mut buf = [0u16; MAX_PATH as usize];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
    let _ = CloseHandle(h);
    if !ok {
        return String::new();
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    std::path::Path::new(&path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}
