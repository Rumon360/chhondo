//! System tray (Windows) / menu bar (macOS) icon with a small menu.
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, TrayIcon, TrayIconBuilder,
};

pub struct Tray {
    _icon: TrayIcon,
    items: Vec<(tray_icon::menu::MenuId, String)>,
}

/// 32×32 rounded square in the accent color with a white dot: the app's placeholder mark.
fn icon() -> Icon {
    let n = 32u32;
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            let corner = (dx.abs() - 10.0).max(0.0).hypot((dy.abs() - 10.0).max(0.0));
            let inside = corner <= 5.0 && dx.abs() <= 15.5 && dy.abs() <= 15.5;
            let dot = dx.hypot(dy) < 5.0;
            let c = match (inside, dot) {
                (false, _) => [0, 0, 0, 0],
                (true, true) => [255, 255, 255, 255],
                (true, false) => [0x6e, 0x5b, 0xff, 255],
            };
            px.extend_from_slice(&c);
        }
    }
    Icon::from_rgba(px, n, n).expect("valid icon buffer")
}

impl Tray {
    /// `entries` are `(action id, label)`; the same id is returned by `poll`.
    pub fn new(entries: &[(&str, &str)]) -> Result<Self, String> {
        let menu = Menu::new();
        let mut items = vec![];
        for (id, label) in entries {
            let item = MenuItem::new(*label, true, None);
            menu.append(&item).map_err(|e| e.to_string())?;
            items.push((item.id().clone(), id.to_string()));
        }
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Chhondo")
            .with_icon(icon())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { _icon: icon, items })
    }

    /// Calls `f` with the action id on a background thread for every menu click.
    pub fn spawn_listener(&self, f: impl Fn(String) + Send + 'static) {
        let items = self.items.clone();
        std::thread::spawn(move || {
            while let Ok(ev) = MenuEvent::receiver().recv() {
                if let Some((_, a)) = items.iter().find(|(id, _)| *id == ev.id) {
                    f(a.clone());
                }
            }
        });
    }

    pub fn poll(&self) -> Option<String> {
        let ev = MenuEvent::receiver().try_recv().ok()?;
        self.items.iter().find(|(id, _)| *id == ev.id).map(|(_, a)| a.clone())
    }
}
