//! Start on login: Windows `HKCU\...\Run`, macOS LaunchAgent (via the `auto-launch` crate).
use auto_launch::AutoLaunchBuilder;

fn build(name: &str) -> Result<auto_launch::AutoLaunch, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    AutoLaunchBuilder::new()
        .set_app_name(name)
        .set_app_path(&exe.to_string_lossy())
        .build()
        .map_err(|e| e.to_string())
}

pub fn set_enabled(name: &str, on: bool) -> Result<(), String> {
    let al = build(name)?;
    if on { al.enable() } else { al.disable() }.map_err(|e| e.to_string())
}

pub fn is_enabled(name: &str) -> bool {
    build(name).and_then(|a| a.is_enabled().map_err(|e| e.to_string())).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_enable_disable_round_trip() {
        let name = "ChhondoAutostartTest";
        set_enabled(name, true).unwrap();
        assert!(is_enabled(name));
        set_enabled(name, false).unwrap();
        assert!(!is_enabled(name));
    }
}
