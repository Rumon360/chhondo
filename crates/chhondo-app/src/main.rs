#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod input;
mod overview;
mod palette;
mod settings_view;
mod theme;
mod ui;

use gpui_platform::application;

fn main() {
    // Test runs set CHHONDO_CONFIG_DIR and are allowed next to a real instance.
    if std::env::var_os("CHHONDO_CONFIG_DIR").is_none() && !chhondo_platform::single_instance::acquire() {
        chhondo_platform::notify::error_box("Chhondo", "Chhondo is already running. Look for its icon in the system tray, or press Alt+Space.");
        return;
    }
    application().with_quit_mode(gpui::QuitMode::Explicit).run(app::start);
}
