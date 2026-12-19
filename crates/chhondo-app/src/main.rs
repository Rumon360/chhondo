#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod assets;
mod input;
mod palette;
mod settings_view;
mod theme;
mod ui;

use gpui_platform::application;

fn main() {
    // Test runs set CHHONDO_CONFIG_DIR and are allowed next to a real instance.
    if std::env::var_os("CHHONDO_CONFIG_DIR").is_none() && !chhondo_platform::single_instance::acquire() {
        chhondo_platform::single_instance::signal_existing();
        return;
    }
    application().with_assets(assets::Assets).with_quit_mode(gpui::QuitMode::Explicit).run(app::start);
}
