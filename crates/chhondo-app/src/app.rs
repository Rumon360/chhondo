//! Application wiring: global state, window management and the OS event loop.
use crate::{overview::OverviewView, palette::PaletteView};
use chhondo_core::{paths::config_dir, Command, Service, Settings, Shortcut};
use chhondo_platform::{hotkeys::HotkeyManager, tray::Tray};
use gpui::{
    prelude::*, px, size, AnyWindowHandle, App, Bounds, Global, WindowBackgroundAppearance, WindowBounds,
    WindowKind, WindowOptions,
};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub enum AppEvent {
    TogglePalette,
    ToggleOverview,
    Jump(usize),
    Next,
    Prev,
    Settings,
    DesktopsChanged,
    Quit,
}

struct ServiceGlobal(Arc<Service>);
impl Global for ServiceGlobal {}

#[derive(Default)]
struct OpenWindows {
    palette: Option<AnyWindowHandle>,
    overview: Option<AnyWindowHandle>,
}
impl Global for OpenWindows {}

pub fn service(cx: &App) -> Arc<Service> {
    cx.global::<ServiceGlobal>().0.clone()
}

fn popup_options(cx: &App, w: f32, h: f32, y_offset: f32) -> WindowOptions {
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

/// Closes the window if it is still open; returns whether one was closed.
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
    let task = cx.open_window(opts, |window, cx| cx.new(|cx| PaletteView::new(svc, window, cx)));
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

pub fn open_overview(cx: &mut App) {
    let prev = cx.global_mut::<OpenWindows>().overview.take();
    close(prev, cx);
    let svc = service(cx);
    let opts = popup_options(cx, 1040., 560., 20.);
    let task = cx.open_window(opts, |window, cx| cx.new(|cx| OverviewView::new(svc, window, cx)));
    cx.spawn(async move |cx| {
        if let Ok(w) = task.await {
            cx.update(|cx| {
                cx.global_mut::<OpenWindows>().overview = Some(w.into());
                cx.activate(true);
            });
        }
    })
    .detach();
}

fn toggle_overview(cx: &mut App) {
    let prev = cx.global_mut::<OpenWindows>().overview.take();
    if !close(prev, cx) {
        open_overview(cx);
    }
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
        AppEvent::ToggleOverview => toggle_overview(cx),
        AppEvent::Next => run(Command::Next),
        AppEvent::Prev => run(Command::Prev),
        AppEvent::Jump(i) => {
            if let Some(d) = svc.snapshot().ok().and_then(|s| s.desktops.into_iter().nth(i)) {
                run(Command::SwitchTo(d.id));
            }
        }
        AppEvent::Settings => crate::settings_view::open(cx),
        AppEvent::DesktopsChanged => cx.update_global::<crate::overview::Generation, _>(|g, _| g.0 += 1),
        AppEvent::Quit => cx.quit(),
    }
}

pub fn start(cx: &mut App) {
    let dir = config_dir();
    let backend: Arc<dyn chhondo_core::DesktopBackend> = match chhondo_platform::default_backend() {
        Ok(b) => Arc::from(b),
        Err(e) => {
            eprintln!("chhondo: {e}");
            cx.quit();
            return;
        }
    };
    let service = Arc::new(Service::new(backend, dir.clone()));
    cx.set_global(ServiceGlobal(service.clone()));
    cx.set_global(OpenWindows::default());
    cx.set_global(crate::overview::Generation::default());

    let (tx, rx) = async_channel::unbounded::<AppEvent>();

    // Desktop changes made anywhere (including by the OS) refresh open windows.
    let t = tx.clone();
    service.backend().subscribe(Box::new(move |_| {
        let _ = t.send_blocking(AppEvent::DesktopsChanged);
    }));

    // Global shortcuts. A shortcut that can't be registered is reported; the rest still work.
    let settings = Settings::load(&dir);
    let mut hotkeys = match HotkeyManager::<AppEvent>::new() {
        Ok(h) => Some(h),
        Err(e) => {
            eprintln!("chhondo: shortcuts unavailable: {e}");
            None
        }
    };
    if let Some(h) = hotkeys.as_mut() {
        let mut bind = |keys: &str, ev: AppEvent| match Shortcut::parse(keys) {
            Ok(s) => {
                if let Err(e) = h.register(&s, ev) {
                    eprintln!("chhondo: {keys}: {e}");
                }
            }
            Err(e) => eprintln!("chhondo: {keys}: {e}"),
        };
        bind(&settings.palette_hotkey, AppEvent::TogglePalette);
        bind(&settings.overview_hotkey, AppEvent::ToggleOverview);
        bind(&settings.next_hotkey, AppEvent::Next);
        bind(&settings.prev_hotkey, AppEvent::Prev);
        for n in 1..=9usize {
            bind(&format!("{}+{n}", settings.switch_prefix), AppEvent::Jump(n - 1));
        }
        let t = tx.clone();
        h.spawn_listener(move |ev| {
            let _ = t.send_blocking(ev);
        });
    }
    // Keep the manager alive for the whole run.
    std::mem::forget(hotkeys);

    // Tray / menu bar.
    match Tray::new(&[
        ("palette", "Open palette"),
        ("overview", "Show overview"),
        ("settings", "Settings…"),
        ("quit", "Quit Chhondo"),
    ]) {
        Ok(tray) => {
            let t = tx.clone();
            tray.spawn_listener(move |id| {
                let ev = match id.as_str() {
                    "palette" => AppEvent::TogglePalette,
                    "overview" => AppEvent::ToggleOverview,
                    "settings" => AppEvent::Settings,
                    _ => AppEvent::Quit,
                };
                let _ = t.send_blocking(ev);
            });
            std::mem::forget(tray);
        }
        Err(e) => eprintln!("chhondo: tray unavailable: {e}"),
    }

    cx.spawn(async move |cx| {
        while let Ok(ev) = rx.recv().await {
            cx.update(|cx| handle(ev, cx));
        }
    })
    .detach();

    // `--show overview|none` is for demos and screenshots; by default the palette appears so launch has feedback.
    let show = std::env::args().skip_while(|a| a != "--show").nth(1).unwrap_or_else(|| "palette".into());
    match show.as_str() {
        "overview" => open_overview(cx),
        "none" => {}
        _ => toggle_palette(cx),
    }
}
