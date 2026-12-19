//! Design tokens. Dark and light palettes; the active one follows the Theme setting (System by default).
//! Every text/background pair in both palettes is checked by `theme_text_contrast_meets_aa`.
use gpui::{rgb, Rgba};
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Theme;

/// One set of colors. Roles, not hues: components ask for `Theme::bg()`, never a raw value.
pub struct Palette {
    pub bg: u32,
    pub surface_hover: u32,
    pub surface_selected: u32,
    pub border: u32,
    pub chip: u32,
    pub text: u32,
    pub text_muted: u32,
    pub text_subtle: u32,
    pub accent: u32,
    pub danger: u32,
    pub free: u32,
    pub busy: u32,
    pub system: u32,
}

pub const DARK: Palette = Palette {
    bg: 0x161618,
    surface_hover: 0x1F1F23,
    surface_selected: 0x2A2A30,
    border: 0x2E2E34,
    chip: 0x26262B,
    text: 0xEDEDF0,
    text_muted: 0xA1A1AB,
    text_subtle: 0x9696A0,
    accent: 0x9B8CFF,
    danger: 0xFF7A85,
    free: 0x4ADE80,
    busy: 0xFBBF24,
    system: 0x60A5FA,
};

/// Same hue family as the dark palette (violet-tinted neutrals), lightness mirrored; status colors darkened to hold 4.5:1.
pub const LIGHT: Palette = Palette {
    bg: 0xFBFBFC,
    surface_hover: 0xF1F1F4,
    surface_selected: 0xE6E6EB,
    border: 0xD6D6DD,
    chip: 0xECECF0,
    text: 0x1A1A1F,
    text_muted: 0x4B4B56,
    text_subtle: 0x585863,
    accent: 0x5B47E0,
    danger: 0xB8202F,
    free: 0x166534,
    busy: 0x92400E,
    system: 0x1D4ED8,
};

static LIGHT_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn set_light(light: bool) {
    LIGHT_ACTIVE.store(light, Ordering::Relaxed);
}

pub fn is_light() -> bool {
    LIGHT_ACTIVE.load(Ordering::Relaxed)
}

fn active() -> &'static Palette {
    if is_light() { &LIGHT } else { &DARK }
}

#[allow(dead_code)]
impl Theme {
    pub fn bg() -> u32 { active().bg }
    pub fn surface_hover() -> u32 { active().surface_hover }
    pub fn surface_selected() -> u32 { active().surface_selected }
    pub fn border() -> u32 { active().border }
    pub fn chip() -> u32 { active().chip }
    pub fn text() -> u32 { active().text }
    pub fn text_muted() -> u32 { active().text_muted }
    pub fn text_subtle() -> u32 { active().text_subtle }
    pub fn accent() -> u32 { active().accent }
    pub fn danger() -> u32 { active().danger }
    pub fn free() -> u32 { active().free }
    pub fn busy() -> u32 { active().busy }
    pub fn system() -> u32 { active().system }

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
        for (mode, p) in [("dark", &DARK), ("light", &LIGHT)] {
            let backgrounds = [p.bg, p.surface_hover, p.surface_selected, p.chip];
            let foregrounds = [
                ("text", p.text),
                ("text_muted", p.text_muted),
                ("text_subtle", p.text_subtle),
                ("accent", p.accent),
                ("danger", p.danger),
                ("free", p.free),
                ("busy", p.busy),
                ("system", p.system),
            ];
            for bg in backgrounds {
                for (name, fg) in foregrounds {
                    let ratio = contrast(fg, bg);
                    assert!(ratio >= 4.5, "{mode} {name} on #{bg:06x} is {ratio:.2}:1, needs 4.5:1");
                }
            }
        }
    }

    #[test]
    fn borders_stay_visible_against_the_background() {
        for (mode, p) in [("dark", &DARK), ("light", &LIGHT)] {
            assert!(contrast(p.border, p.bg) >= 1.2, "{mode} border vanishes into the background");
        }
    }
}
