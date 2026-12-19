//! Small shared building blocks.
use crate::theme::{c, Theme};
use gpui::{div, prelude::*, px, AnyElement, FontWeight, IntoElement};

/// A keyboard hint chip such as `↵`.
pub fn kbd(label: &str) -> AnyElement {
    div()
        .px(px(6.))
        .h(px(20.))
        .min_w(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .bg(c(Theme::CHIP))
        .border_1()
        .border_color(c(Theme::BORDER))
        .text_size(px(Theme::FONT_LABEL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(c(Theme::TEXT_MUTED))
        .child(label.to_string())
        .into_any_element()
}

/// `↵ Open` style footer hint.
pub fn hint(key: &str, label: &str) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(kbd(key))
        .child(div().text_size(px(Theme::FONT_LABEL)).text_color(c(Theme::TEXT_SUBTLE)).child(label.to_string()))
        .into_any_element()
}
