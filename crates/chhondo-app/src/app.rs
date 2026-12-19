use crate::palette::PaletteView;
use chhondo_core::{paths::config_dir, BindingAction, Command, Service, Settings, Shortcut, ThemeMode};
use chhondo_platform::{hotkeys::HotkeyManager, tray::Tray};
use gpui::{
    prelude::*, px, size, AnyWindowHandle, App, Bounds, Global, WindowBackgroundAppearance, WindowBounds,
    WindowAppearance, WindowKind, WindowOptions,
};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub enum AppEvent {
    TogglePalette,
    SwitchTo(chhondo_core::DesktopId),
    Next,
    Prev,
    Settings,
    DesktopsChanged,
    Quit,
}

/// Bumped whenever the OS reports a desktop change; open views reload.
#[derive(Default)]
pub struct Generation(pub u64);
impl Global for Generation {}

struct ServiceGlobal(Arc<Service>);
impl Global for ServiceGlobal {}

#[derive(Default)]
struct OpenWindows {
    palette: Option<AnyWindowHandle>,
    settings: Option<AnyWindowHandle>,
}
impl Global for OpenWindows {}

pub fn service(cx: &App) -> Arc<Service> {
    cx.global::<ServiceGlobal>().0.clone()
}

/// Picks the palette for `mode` (System asks the OS) and redraws every open window.
pub fn apply_theme(cx: &mut App, mode: ThemeMode) {
    let light = match mode {
        ThemeMode::Light => true,
        ThemeMode::Dark => false,
        ThemeMode::System => matches!(cx.window_appearance(), WindowAppearance::Light | WindowAppearance::VibrantLight),
    };
    crate::theme::set_light(light);
    cx.refresh_windows();
}

/// Re-applies the theme when the OS appearance changes, which matters only while the mode is System.
pub fn follow_system_theme(window: &mut gpui::Window) {
    window
        .observe_window_appearance(|_, cx| {
            let mode = current_settings(cx).theme;
            if mode == ThemeMode::System {
                apply_theme(cx, mode);
            }
        })
        .detach();
}

pub fn popup_options(cx: &App, w: f32, h: f32, y_offset: f32) -> WindowOptions {
    let mut bounds = Bounds::centered(None, size(px(w), px(h)), cx);
    bounds.origin.y -= px(y_offset);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        focus: true,
        show: true,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    }
}

fn close(handle: Option<AnyWindowHandle>, cx: &mut App) -> bool {
    match handle {
        Some(h) => h.update(cx, |_, window, _| window.remove_window()).is_ok(),
        None => false,
    }
}

pub fn toggle_palette(cx: &mut App) {
    let prev = cx.global_mut::<OpenWindows>().palette.take();
    if close(prev, cx) {
        return;
    }
    let svc = service(cx);
    let opts = popup_options(cx, 680., 460., 70.);
    let task = cx.open_window(opts, |window, cx| {
        follow_system_theme(window);
        cx.new(|cx| PaletteView::new(svc, window, cx))
    });
    cx.spawn(async move |cx| {
        if let Ok(w) = task.await {
            cx.update(|cx| {
                cx.global_mut::<OpenWindows>().palette = Some(w.into());
                cx.activate(true);
            });
        }
    })
    .detach();
}

pub fn open_settings(cx: &mut App) {
    open_settings_on(None, cx)
}

pub fn open_settings_on(page: Option<&'static str>, cx: &mut App) {
    if let Some(h) = cx.global::<OpenWindows>().settings {
        if h.update(cx, |_, window, _| window.activate_window()).is_ok() {
            cx.activate(true);
            return;
        }
    }
    let opts = crate::settings_view::window_options(cx);
    let task = cx.open_window(opts, move |window, cx| {
        follow_system_theme(window);
        cx.new(|cx| crate::settings_view::create(page, window, cx))
    });
    cx.spawn(async move |cx| {
        if let Ok(w) = task.await {
            cx.update(|cx| {
                cx.global_mut::<OpenWindows>().settings = Some(w.into());
                cx.activate(true);
            });
        }
    })
    .detach();
}

fn handle(ev: AppEvent, cx: &mut App) {
    let svc = service(cx);
    let run = |c: Command| {
        if let Err(m) = svc.execute(&c) {
            eprintln!("chhondo: {m}");
        }
    };
    match ev {
        AppEvent::TogglePalette => toggle_palette(cx),
        AppEvent::Next => run(Command::Next),
        AppEvent::Prev => run(Command::Prev),
        AppEvent::SwitchTo(id) => run(Command::SwitchTo(id)),
        AppEvent::Settings => open_settings(cx),
        AppEvent::DesktopsChanged => {
            cx.update_global::<Generation, _>(|g, _| g.0 += 1);
            // Default jump keys follow desktop positions, so they are re-assigned when desktops change.
            // Switching desktops also lands here; only re-register when a binding actually moved.
            if !cx.global::<Hotkeys>().paused {
                let s = current_settings(cx);
                apply_shortcuts_if_changed(cx, &s);
            }
        }
        AppEvent::Quit => cx.quit(),
    }
}

pub fn start(cx: &mut App) {
    if let Err(e) = cx.text_system().add_fonts(vec![std::borrow::Cow::Borrowed(crate::assets::FONT)]) {
        eprintln!("chhondo: font: {e}");
    }
    let dir = config_dir();
    // CHHONDO_DEMO=1 runs on four pretend desktops, for screenshots and trying the UI without touching real ones.
    let demo = std::env::var_os("CHHONDO_DEMO").is_some();
    let backend: Arc<dyn chhondo_core::DesktopBackend> = match if demo {
        Ok(Box::new(chhondo_core::FakeBackend::new(4)) as Box<dyn chhondo_core::DesktopBackend>)
    } else {
        chhondo_platform::default_backend()
    } {
        Ok(b) => Arc::from(b),
        Err(e) => {
            chhondo_core::paths::log_line(&dir, &format!("startup failed: {e}"));
            chhondo_platform::notify::error_box("Chhondo can't start", &e.to_string());
            cx.quit();
            return;
        }
    };
    let service = Arc::new(Service::new(backend, dir.clone()));
    if demo {
        for (i, name) in ["Work", "Study", "Gaming", "Music"].iter().enumerate() {
            let _ = service.rename(&chhondo_core::DesktopId(format!("fake-{i}")), name);
        }
    }
    cx.set_global(ServiceGlobal(service.clone()));
    cx.set_global(OpenWindows::default());
    cx.set_global(Generation::default());

    let (tx, rx) = async_channel::unbounded::<AppEvent>();

    let t = tx.clone();
    service.backend().subscribe(Box::new(move |_| {
        let _ = t.send_blocking(AppEvent::DesktopsChanged);
    }));

    // Global shortcuts. A shortcut that can't be registered is reported; the rest still work.
    let settings = Settings::load(&dir);
    let mut manager = match HotkeyManager::<AppEvent>::new() {
        Ok(h) => Some(h),
        Err(e) => {
            chhondo_core::paths::log_line(&dir, &format!("shortcuts unavailable: {e}"));
            None
        }
    };
    if let Some(m) = manager.as_mut() {
        let t = tx.clone();
        m.spawn_listener(move |ev| {
            let _ = t.send_blocking(ev);
        });
    }
    cx.set_global(Hotkeys { mgr: manager, paused: false, applied: None });
    cx.set_global(SettingsGlobal { current: settings.clone(), dir: dir.clone() });
    apply_theme(cx, settings.theme);
    let mut issues = vec![];
    for (what, e) in apply_shortcuts(cx, &settings) {
        issues.push(format!("{what}: {e}"));
    }
    let desktops = service.snapshot().map(|s| s.desktops).unwrap_or_default();
    if let Err(e) = settings.validate(&desktops) {
        if !issues.contains(&e) {
            issues.push(e);
        }
    }
    for i in &issues {
        chhondo_core::paths::log_line(&dir, &format!("shortcut problem: {i}"));
    }
    cx.set_global(StartupIssues(issues));

    let t = tx.clone();
    chhondo_platform::single_instance::on_second_launch(move || {
        let _ = t.send_blocking(AppEvent::Settings);
    });

    match Tray::new(&[
        ("palette", "Search desktops"),
        ("settings", "Settings"),
        ("quit", "Quit"),
    ]) {
        Ok(tray) => {
            let t = tx.clone();
            tray.spawn_listener(move |id| {
                let ev = match id.as_str() {
                    "palette" => AppEvent::TogglePalette,
                    "settings" => AppEvent::Settings,
                    _ => AppEvent::Quit,
                };
                let _ = t.send_blocking(ev);
            });
            std::mem::forget(tray);
        }
        Err(e) => chhondo_core::paths::log_line(&dir, &format!("tray unavailable: {e}")),
    }

    cx.spawn(async move |cx| {
        while let Ok(ev) = rx.recv().await {
            cx.update(|cx| handle(ev, cx));
        }
    })
    .detach();

    // Launching the app opens Settings. Start on login passes `--show none` so it starts quietly in the tray.
    let show = std::env::args().skip_while(|a| a != "--show").nth(1).unwrap_or_else(|| "settings".into());
    match show.as_str() {
        "settings" => open_settings(cx),
        "shortcuts" => open_settings_on(Some("shortcuts"), cx),
        "general" => open_settings_on(Some("general"), cx),
        "ports" => open_settings_on(Some("ports"), cx),
        "none" => {}
        _ => toggle_palette(cx),
    }
}

struct Hotkeys {
    mgr: Option<HotkeyManager<AppEvent>>,
    /// True while the settings view is recording a key: global shortcuts are off so the pressed combo is captured.
    paused: bool,
    /// What is registered now, when every binding registered without error. `None` after any failure, so it is retried.
    applied: Option<Vec<chhondo_core::Binding>>,
}
impl Global for Hotkeys {}

struct SettingsGlobal {
    current: Settings,
    dir: std::path::PathBuf,
}
impl Global for SettingsGlobal {}

pub fn current_settings(cx: &App) -> Settings {
    cx.global::<SettingsGlobal>().current.clone()
}

/// Registers every shortcut in `s`, replacing what was registered. Each binding is tried on its own:
/// one that fails (taken by another app, mistyped) is returned as `(what, reason)` and the rest stay active.
pub fn apply_shortcuts(cx: &mut App, s: &Settings) -> Vec<(String, String)> {
    register_shortcuts(cx, s, true)
}

/// Like `apply_shortcuts`, but leaves the registered keys alone when nothing changed since the last clean apply.
pub fn apply_shortcuts_if_changed(cx: &mut App, s: &Settings) -> Vec<(String, String)> {
    register_shortcuts(cx, s, false)
}

fn register_shortcuts(cx: &mut App, s: &Settings, force: bool) -> Vec<(String, String)> {
    let desktops = service(cx).snapshot().map(|s| s.desktops).unwrap_or_default();
    let bindings = s.all_bindings(&desktops);
    let hk = cx.global_mut::<Hotkeys>();
    if !force && hk.applied.as_ref() == Some(&bindings) {
        return vec![];
    }
    let Some(m) = hk.mgr.as_mut() else {
        return vec![("Shortcuts".into(), "Global shortcuts aren't available".into())];
    };
    m.unregister_all();
    hk.paused = false;
    hk.applied = None;
    let snapshot = bindings.clone();
    let mut errors = vec![];
    for b in bindings {
        let ev = match b.action {
            BindingAction::Palette => AppEvent::TogglePalette,
            BindingAction::Overview => AppEvent::Settings,
            BindingAction::Next => AppEvent::Next,
            BindingAction::Prev => AppEvent::Prev,
            BindingAction::Desktop(id) => AppEvent::SwitchTo(id),
        };
        let result = Shortcut::parse(&b.keys).map_err(|e| e.to_string()).and_then(|sc| m.register(&sc, ev).map_err(|e| e.to_string()));
        if let Err(e) = result {
            errors.push((b.what, e));
        }
    }
    if errors.is_empty() {
        hk.applied = Some(snapshot);
    }
    errors
}

#[derive(Default)]
pub struct StartupIssues(pub Vec<String>);
impl Global for StartupIssues {}

pub fn pause_shortcuts(cx: &mut App) {
    let hk = cx.global_mut::<Hotkeys>();
    hk.paused = true;
    hk.applied = None;
    if let Some(m) = hk.mgr.as_mut() {
        m.unregister_all();
    }
}

/// Applies, then saves, new settings. On failure nothing changes and the old shortcuts are restored.
pub fn commit_settings(cx: &mut App, new: Settings) -> Result<(), String> {
    let old = current_settings(cx);
    // A settings file that was already broken must not block unrelated changes.
    let desktops = service(cx).snapshot().map(|s| s.desktops).unwrap_or_default();
    if old.validate(&desktops).is_ok() {
        new.validate(&desktops)?;
    }
    let changed = old.changed_bindings(&new, &desktops);
    let errors = apply_shortcuts(cx, &new);
    if let Some((what, e)) = errors.iter().find(|(w, _)| changed.contains(w)) {
        let message = format!("{what}: {e}");
        apply_shortcuts(cx, &old);
        return Err(message);
    }
    let dir = cx.global::<SettingsGlobal>().dir.clone();
    new.save(&dir).map_err(|_| "Couldn't save settings".to_string())?;
    if new.autostart != old.autostart {
        if let Err(e) = chhondo_platform::autostart::set_enabled("Chhondo", new.autostart) {
            eprintln!("chhondo: autostart: {e}");
            let mut reverted = new.clone();
            reverted.autostart = old.autostart;
            let _ = reverted.save(&dir);
            cx.global_mut::<SettingsGlobal>().current = reverted;
            return Err("Couldn't change start on login".into());
        }
    }
    cx.global_mut::<SettingsGlobal>().current = new.clone();
    if new.theme != old.theme {
        apply_theme(cx, new.theme);
    }
    Ok(())
}
