//! Icons and the UI font, compiled into the executable so nothing is loaded from disk.
use gpui::{AssetSource, SharedString};
use std::borrow::Cow;

pub const FONT: &[u8] = include_bytes!("../../../assets/fonts/Inter.ttf");

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let svg = match path {
            "icons/grip-vertical.svg" => include_str!("../../../assets/icons/grip-vertical.svg"),
            "icons/chevron-right.svg" => include_str!("../../../assets/icons/chevron-right.svg"),
            "icons/chevron-left.svg" => include_str!("../../../assets/icons/chevron-left.svg"),
            "icons/settings.svg" => include_str!("../../../assets/icons/settings.svg"),
            "icons/plus.svg" => include_str!("../../../assets/icons/plus.svg"),
            "icons/trash-2.svg" => include_str!("../../../assets/icons/trash-2.svg"),
            "icons/pencil.svg" => include_str!("../../../assets/icons/pencil.svg"),
            "icons/arrow-up.svg" => include_str!("../../../assets/icons/arrow-up.svg"),
            "icons/arrow-down.svg" => include_str!("../../../assets/icons/arrow-down.svg"),
            "icons/corner-down-left.svg" => include_str!("../../../assets/icons/corner-down-left.svg"),
            "icons/delete.svg" => include_str!("../../../assets/icons/delete.svg"),
            "icons/monitor.svg" => include_str!("../../../assets/icons/monitor.svg"),
            "icons/keyboard.svg" => include_str!("../../../assets/icons/keyboard.svg"),
            "icons/sliders.svg" => include_str!("../../../assets/icons/sliders.svg"),
            "icons/network.svg" => include_str!("../../../assets/icons/network.svg"),
            "icons/refresh-cw.svg" => include_str!("../../../assets/icons/refresh-cw.svg"),
            "icons/x.svg" => include_str!("../../../assets/icons/x.svg"),
            "icons/search.svg" => include_str!("../../../assets/icons/search.svg"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(svg.as_bytes())))
    }

    fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(vec![])
    }
}
