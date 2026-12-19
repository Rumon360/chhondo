//! Design tokens. Dark only. Every text/background pair is checked by `theme_text_contrast_meets_aa`.
use gpui::{rgb, Rgba};

pub struct Theme;

#[allow(dead_code)]
impl Theme {
    // Surfaces
    pub const BG: u32 = 0x161618;
    pub const SURFACE_HOVER: u32 = 0x1F1F23;
    pub const SURFACE_SELECTED: u32 = 0x2A2A30;
    pub const BORDER: u32 = 0x2E2E34;
    pub const CHIP: u32 = 0x26262B;
    // Text
    pub const TEXT: u32 = 0xEDEDF0;
    pub const TEXT_MUTED: u32 = 0xA1A1AB;
    pub const TEXT_SUBTLE: u32 = 0x9696A0;
    // Colors
    pub const ACCENT: u32 = 0x9B8CFF;
    pub const DANGER: u32 = 0xFF7A85;
    // Port states.
    pub const FREE: u32 = 0x4ADE80;
    pub const BUSY: u32 = 0xFBBF24;
    pub const SYSTEM: u32 = 0x60A5FA;

    // Type scale (px): role → size. Weights ≥ 400 throughout.
    pub const FONT_INPUT: f32 = 16.0;
    pub const FONT_BODY: f32 = 14.0;
    pub const FONT_CAPTION: f32 = 13.0;
    pub const FONT_LABEL: f32 = 12.0;

    // Geometry: outer radius = inner radius + padding (8 + 6 = 14).
    pub const RADIUS_WINDOW: f32 = 14.0;
    pub const RADIUS_ROW: f32 = 8.0;
    pub const PAD_LIST: f32 = 6.0;
    pub const RADIUS_ICON: f32 = 6.0;

    // Settings layout. One content edge: text and icons sit EDGE from the window side.
    // Surfaces (tabs, rows, buttons) start INSET in and pad SURFACE_PAD, so INSET + SURFACE_PAD = EDGE.
    pub const EDGE: f32 = 20.0;
    pub const INSET: f32 = 8.0;
    pub const SURFACE_PAD: f32 = 12.0;
    pub const BAR_H: f32 = 52.0;
    pub const ROW_H: f32 = 44.0;
    /// Fixed slot for the row action icons (4 × 28 px + 3 × 4 px gaps), so key chips line up on every row.
    pub const ROW_ACTIONS_W: f32 = 124.0;

    // Motion (ms). Frequent, keyboard-driven UI: short and ease-out only.
    pub const ENTER_MS: u64 = 140;

    /// Inter, bundled in the executable so it looks the same on every system.
    pub const FONT: &'static str = "Inter";
}

pub fn c(hex: u32) -> Rgba {
    rgb(hex)
}

#[cfg(test)]
fn luminance(hex: u32) -> f64 {
    let ch = |v: u32| {
        let s = v as f64 / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * ch((hex >> 16) & 0xff) + 0.7152 * ch((hex >> 8) & 0xff) + 0.0722 * ch(hex & 0xff)
}

#[cfg(test)]
fn contrast(a: u32, b: u32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_text_contrast_meets_aa() {
        let backgrounds = [Theme::BG, Theme::SURFACE_HOVER, Theme::SURFACE_SELECTED, Theme::CHIP];
        let foregrounds = [
            ("TEXT", Theme::TEXT),
            ("TEXT_MUTED", Theme::TEXT_MUTED),
            ("TEXT_SUBTLE", Theme::TEXT_SUBTLE),
            ("ACCENT", Theme::ACCENT),
            ("DANGER", Theme::DANGER),
            ("FREE", Theme::FREE),
            ("BUSY", Theme::BUSY),
            ("SYSTEM", Theme::SYSTEM),
        ];
        for bg in backgrounds {
            for (name, fg) in foregrounds {
                let ratio = contrast(fg, bg);
                assert!(ratio >= 4.5, "{name} on #{bg:06x} is {ratio:.2}:1, needs 4.5:1");
            }
        }
    }
}
