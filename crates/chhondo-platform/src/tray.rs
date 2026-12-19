//! System tray (Windows) / menu bar (macOS) icon with a small menu.
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, TrayIcon, TrayIconBuilder,
};

pub struct Tray {
    _icon: TrayIcon,
    items: Vec<(tray_icon::menu::MenuId, String)>,
}

/// The Chhondo logo, 32×32 RGBA, generated from `assets/logo/chhondo.png`.
fn icon() -> Icon {
    const RGBA: &[u8] = include_bytes!("../../../assets/logo/tray-32.rgba");
    Icon::from_rgba(RGBA.to_vec(), 32, 32).expect("valid icon buffer")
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
