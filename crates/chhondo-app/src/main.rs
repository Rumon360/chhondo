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
    application().with_quit_mode(gpui::QuitMode::Explicit).run(app::start);
}
