//! Overview: every desktop as a card listing its windows. Fully keyboard driven.
use crate::{
    input::LineInput,
    theme::{c, Theme},
    ui::hint,
};
use chhondo_core::{display_name, Command, Desktop, Service, Snapshot, WindowId, WindowInfo};
use gpui::{
    div, prelude::*, px, Animation, AnimationExt, AnyElement, App, Context, FocusHandle, Focusable, FontWeight,
    Global, KeyDownEvent, Window,
};
use std::{sync::Arc, time::Duration};

/// Bumped whenever the OS reports a desktop change; open views reload.
#[derive(Default)]
pub struct Generation(pub u64);
impl Global for Generation {}

enum Mode {
    Browse,
    Rename(LineInput),
    /// Moving a window: `target` is the desktop index being chosen.
    Move { window: WindowId, title: String, target: usize },
    ConfirmDelete,
}

pub struct OverviewView {
    service: Arc<Service>,
    snap: Snapshot,
    /// Selected desktop index, and selected window within it (None = the card header).
    desktop: usize,
    window: Option<usize>,
    mode: Mode,
    message: Option<String>,
    focus: FocusHandle,
}

impl OverviewView {
    pub fn new(service: Arc<Service>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let snap = service.snapshot().unwrap_or_default();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.observe_window_activation(window, |_, window, _| {
            if !window.is_window_active() {
                window.remove_window();
            }
        })
        .detach();
        cx.observe_global::<Generation>(|this, cx| {
            this.reload();
            cx.notify();
        })
        .detach();
        let desktop = snap.desktops.iter().position(|d| d.is_current).unwrap_or(0);
        Self { service, snap, desktop, window: None, mode: Mode::Browse, message: None, focus }
    }

    /// Re-reads the OS state and keeps the selection valid even if desktops vanished.
    fn reload(&mut self) {
        if let Ok(s) = self.service.snapshot() {
            self.snap = s;
        }
        self.clamp();
    }

    fn clamp(&mut self) {
        self.desktop = self.desktop.min(self.snap.desktops.len().saturating_sub(1));
        let n = self.windows_on(self.desktop).len();
        if let Some(w) = self.window {
            self.window = if n == 0 { None } else { Some(w.min(n - 1)) };
        }
        if let Mode::Move { target, .. } = &mut self.mode {
            *target = (*target).min(self.snap.desktops.len().saturating_sub(1));
        }
    }

    fn windows_on(&self, desktop: usize) -> Vec<&WindowInfo> {
        let Some(d) = self.snap.desktops.get(desktop) else { return vec![] };
        self.snap.windows.iter().filter(|w| w.desktop == d.id).collect()
    }

    fn current_desktop(&self) -> Option<&Desktop> {
        self.snap.desktops.get(self.desktop)
    }

    fn step_desktop(&mut self, delta: isize) {
        let n = self.snap.desktops.len() as isize;
        if n > 0 {
            self.desktop = (self.desktop as isize + delta).rem_euclid(n) as usize;
            self.clamp();
        }
    }

    fn fail(&mut self, e: String) {
        self.message = Some(e);
        self.reload();
    }

    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = ev.keystroke.key.as_str();
        self.message = None;
        let caps = self.service.capabilities();
        match &mut self.mode {
            Mode::Rename(input) => match key {
                "escape" => self.mode = Mode::Browse,
                "enter" => {
                    let name = input.text().to_string();
                    if let Some(id) = self.current_desktop().map(|d| d.id.clone()) {
                        match self.service.rename(&id, &name) {
                            Ok(()) => self.reload(),
                            Err(m) => self.message = Some(m),
                        }
                    }
                    self.mode = Mode::Browse;
                }
                "backspace" if ev.keystroke.modifiers.control => input.backspace_word(),
                "backspace" => input.backspace(),
                "delete" => input.delete(),
                "left" => input.left(),
                "right" => input.right(),
                "home" => input.home(),
                "end" => input.end(),
                _ => {
                    if let (Some(ch), false) = (&ev.keystroke.key_char, ev.keystroke.modifiers.control) {
                        input.insert(ch);
                    }
                }
            },
            Mode::Move { window: w, target, .. } => match key {
                "escape" => self.mode = Mode::Browse,
                "left" | "right" => {
                    let n = self.snap.desktops.len();
                    *target = (*target + if key == "right" { 1 } else { n - 1 }) % n.max(1);
                }
                "enter" => {
                    let (w, t) = (*w, *target);
                    if let Some(to) = self.snap.desktops.get(t).map(|d| d.id.clone()) {
                        if let Err(m) = self.service.execute(&Command::MoveWindowTo(w, to)) {
                            self.fail(m);
                        }
                    }
                    self.mode = Mode::Browse;
                    self.reload();
                }
                _ => {}
            },
            Mode::ConfirmDelete => match key {
                "enter" => {
                    if let Some(id) = self.current_desktop().map(|d| d.id.clone()) {
                        if let Err(m) = self.service.execute(&Command::Remove(id)) {
                            self.fail(m);
                        }
                    }
                    self.mode = Mode::Browse;
                    self.reload();
                }
                _ => self.mode = Mode::Browse,
            },
            Mode::Browse => match key {
                "escape" => window.remove_window(),
                "left" => self.step_desktop(-1),
                "right" => self.step_desktop(1),
                "down" => {
                    let n = self.windows_on(self.desktop).len();
                    self.window = match self.window {
                        None if n > 0 => Some(0),
                        Some(i) if i + 1 < n => Some(i + 1),
                        other => other,
                    };
                }
                "up" => self.window = self.window.and_then(|i| i.checked_sub(1)),
                "enter" => {
                    if let Some(id) = self.current_desktop().map(|d| d.id.clone()) {
                        match self.service.execute(&Command::SwitchTo(id)) {
                            Ok(()) => window.remove_window(),
                            Err(m) => self.fail(m),
                        }
                    }
                }
                "r" => {
                    let name = self.current_desktop().map(|d| d.name.clone()).unwrap_or_default();
                    self.mode = Mode::Rename(LineInput::with_text(&name));
                }
                "m" if caps.can_move_window => {
                    if let Some(i) = self.window {
                        let w = self.windows_on(self.desktop)[i].clone();
                        self.mode = Mode::Move { window: w.id, title: w.title, target: self.desktop };
                    } else {
                        self.message = Some("Select a window first (↓), then press M".into());
                    }
                }
                "n" if caps.can_create => match self.service.execute(&Command::Create) {
                    Ok(()) => {
                        self.reload();
                        self.desktop = self.snap.desktops.len().saturating_sub(1);
                        self.window = None;
                    }
                    Err(m) => self.fail(m),
                },
                "backspace" | "delete" if caps.can_remove => {
                    if self.snap.desktops.len() <= 1 {
                        self.message = Some("Can't delete the only desktop".into());
                    } else {
                        self.mode = Mode::ConfirmDelete;
                    }
                }
                d if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() && d != "0" => {
                    let i = (d.as_bytes()[0] - b'1') as usize;
                    if i < self.snap.desktops.len() {
                        self.desktop = i;
                        self.window = None;
                    }
                }
                _ => {}
            },
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn card(&self, i: usize, d: &Desktop) -> AnyElement {
        let selected = i == self.desktop;
        let moving_target = matches!(&self.mode, Mode::Move { target, .. } if *target == i);
        let wins = self.windows_on(i);
        let header_selected = selected && self.window.is_none() && matches!(self.mode, Mode::Browse | Mode::Rename(_) | Mode::ConfirmDelete);
        let title: AnyElement = match (&self.mode, selected) {
            (Mode::Rename(input), true) => div()
                .flex()
                .items_center()
                .text_color(c(Theme::TEXT))
                .child(input.before_cursor().to_string())
                .child(div().w(px(1.5)).h(px(16.)).bg(c(Theme::ACCENT)))
                .child(input.after_cursor().to_string())
                .into_any_element(),
            _ => div().truncate().child(display_name(d)).into_any_element(),
        };
        let mut body: Vec<AnyElement> = wins
            .iter()
            .enumerate()
            .map(|(wi, w)| {
                let sel = selected && self.window == Some(wi);
                div()
                    .h(px(40.))
                    .flex_none()
                    .px(px(8.))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .rounded(px(Theme::RADIUS_ROW))
                    .bg(c(if sel { Theme::SURFACE_SELECTED } else { Theme::SURFACE_HOVER }))
                    .child(div().truncate().text_size(px(Theme::FONT_BODY)).text_color(c(Theme::TEXT)).child(w.title.clone()))
                    .child(div().truncate().text_size(px(Theme::FONT_LABEL)).text_color(c(Theme::TEXT_SUBTLE)).child(w.app_name.clone()))
                    .into_any_element()
            })
            .collect();
        if body.is_empty() {
            body.push(
                div()
                    .h(px(40.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .text_size(px(Theme::FONT_CAPTION))
                    .text_color(c(Theme::TEXT_SUBTLE))
                    .child("No windows")
                    .into_any_element(),
            );
        }
        div()
            .w(px(232.))
            .flex_none()
            .h_full()
            .p(px(4.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .rounded(px(12.))
            .bg(c(Theme::SURFACE_HOVER))
            .border_1()
            .border_color(c(if moving_target || (selected && !matches!(self.mode, Mode::Move { .. })) { Theme::ACCENT } else { Theme::BORDER }))
            .child(
                div()
                    .h(px(40.))
                    .flex_none()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(Theme::RADIUS_ROW))
                    .bg(c(if header_selected { Theme::SURFACE_SELECTED } else { Theme::SURFACE_HOVER }))
                    .text_size(px(Theme::FONT_BODY))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(Theme::TEXT))
                    .child(
                        div()
                            .size(px(22.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(5.))
                            .bg(c(Theme::CHIP))
                            .text_size(px(Theme::FONT_LABEL))
                            .text_color(c(if d.is_current { Theme::ACCENT } else { Theme::TEXT_MUTED }))
                            .child((i + 1).to_string()),
                    )
                    .child(div().flex_1().min_w_0().child(title))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(Theme::FONT_LABEL))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(c(Theme::TEXT_SUBTLE))
                            .child(if d.is_current { format!("Current · {}", wins.len()) } else { wins.len().to_string() }),
                    ),
            )
            .child(
                div()
                    .id(("card-body", i))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(body),
            )
            .into_any_element()
    }

    fn footer(&self) -> AnyElement {
        let bar = div()
            .h(px(40.))
            .flex_none()
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(14.))
            .border_t_1()
            .border_color(c(Theme::BORDER));
        if let Some(m) = &self.message {
            return bar.text_size(px(Theme::FONT_CAPTION)).text_color(c(Theme::DANGER)).child(m.clone()).into_any_element();
        }
        let caps = self.service.capabilities();
        match &self.mode {
            Mode::Browse => {
                let mut b = bar.child(hint("↵", "Switch")).child(hint("←→", "Desktop")).child(hint("↓", "Windows")).child(hint("R", "Rename"));
                if caps.can_move_window {
                    b = b.child(hint("M", "Move window"));
                }
                if caps.can_create {
                    b = b.child(hint("N", "New"));
                }
                if caps.can_remove {
                    b = b.child(hint("⌫", "Delete"));
                }
                b.child(hint("esc", "Close"))
            }
            Mode::Rename(_) => bar.child(hint("↵", "Save name")).child(hint("esc", "Cancel")),
            Mode::Move { title, .. } => bar
                .child(div().truncate().max_w(px(320.)).text_size(px(Theme::FONT_CAPTION)).text_color(c(Theme::TEXT_MUTED)).child(format!("Move “{title}” to…")))
                .child(hint("←→", "Choose desktop"))
                .child(hint("↵", "Move"))
                .child(hint("esc", "Cancel")),
            Mode::ConfirmDelete => bar
                .child(div().text_size(px(Theme::FONT_CAPTION)).text_color(c(Theme::DANGER)).child("Delete this desktop? Its windows move to a neighbour."))
                .child(hint("↵", "Delete"))
                .child(hint("esc", "Cancel")),
        }
        .into_any_element()
    }
}

impl Focusable for OverviewView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl gpui::Render for OverviewView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cards: Vec<AnyElement> = self.snap.desktops.iter().enumerate().map(|(i, d)| self.card(i, d)).collect();
        div()
            .id("overview")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.on_key(ev, window, cx)))
            .size_full()
            .flex()
            .flex_col()
            .bg(c(Theme::BG))
            .border_1()
            .border_color(c(Theme::BORDER))
            .rounded(px(20.))
            .overflow_hidden()
            .font_family("Segoe UI Variable Text")
            .child(
                div()
                    .h(px(52.))
                    .flex_none()
                    .px(px(18.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .text_size(px(Theme::FONT_BODY))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(Theme::TEXT))
                    .child("Desktops")
                    .child(
                        div()
                            .text_size(px(Theme::FONT_CAPTION))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(c(Theme::TEXT_SUBTLE))
                            .child(format!("{} total · {} windows", self.snap.desktops.len(), self.snap.windows.len())),
                    ),
            )
            .child(
                div()
                    .id("overview-cards")
                    .flex_1()
                    .min_h_0()
                    .p(px(8.))
                    .flex()
                    .gap(px(8.))
                    .overflow_x_scroll()
                    .children(cards),
            )
            .child(self.footer())
            .with_animation(
                "overview-enter",
                Animation::new(Duration::from_millis(Theme::ENTER_MS)).with_easing(gpui::ease_out_quint()),
                |el, t| el.opacity(t),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chhondo_core::{DesktopBackend, DesktopId, FakeBackend};
    use gpui::TestAppContext;

    fn setup(tag: &str, n: usize) -> (Arc<Service>, Arc<FakeBackend>) {
        let dir = std::env::temp_dir().join(format!("chhondo-ov-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fake = Arc::new(FakeBackend::new(n));
        let ds = fake.list_desktops().unwrap();
        fake.add_window(WindowId(1), "Mail", "outlook", &ds[0].id);
        fake.add_window(WindowId(2), "Notes", "notepad", &ds[0].id);
        (Arc::new(Service::new(fake.clone(), dir)), fake)
    }

    #[gpui::test]
    fn rename_with_r_saves(cx: &mut TestAppContext) {
        let (svc, _) = setup("rename", 2);
        let (_v, cx) = cx.add_window_view(|w, cx| OverviewView::new(svc.clone(), w, cx));
        cx.simulate_keystrokes("r");
        cx.simulate_input("Work");
        cx.simulate_keystrokes("enter");
        assert_eq!(svc.snapshot().unwrap().desktops[0].name, "Work");
    }

    #[gpui::test]
    fn move_window_with_m_and_arrows(cx: &mut TestAppContext) {
        let (svc, fake) = setup("move", 2);
        let (_v, cx) = cx.add_window_view(|w, cx| OverviewView::new(svc, w, cx));
        cx.simulate_keystrokes("down m right enter");
        let ws = fake.list_windows().unwrap();
        let d1 = fake.list_desktops().unwrap()[1].id.clone();
        assert_eq!(ws[0].desktop, d1);
        assert_ne!(ws[1].desktop, d1);
    }

    #[gpui::test]
    fn delete_requires_confirmation(cx: &mut TestAppContext) {
        let (svc, fake) = setup("del", 2);
        let (_v, cx) = cx.add_window_view(|w, cx| OverviewView::new(svc, w, cx));
        cx.simulate_keystrokes("backspace escape");
        assert_eq!(fake.list_desktops().unwrap().len(), 2);
        cx.simulate_keystrokes("backspace enter");
        assert_eq!(fake.list_desktops().unwrap().len(), 1);
    }

    #[gpui::test]
    fn delete_last_desktop_is_refused_without_panic(cx: &mut TestAppContext) {
        let (svc, fake) = setup("last", 1);
        let (v, cx) = cx.add_window_view(|w, cx| OverviewView::new(svc, w, cx));
        cx.simulate_keystrokes("backspace");
        assert_eq!(fake.list_desktops().unwrap().len(), 1);
        v.read_with(cx, |v, _| assert_eq!(v.message.as_deref(), Some("Can't delete the only desktop")));
    }

    #[gpui::test]
    fn selection_survives_desktop_removed_externally(cx: &mut TestAppContext) {
        let (svc, fake) = setup("ext", 3);
        let (v, cx) = cx.add_window_view(|w, cx| OverviewView::new(svc, w, cx));
        cx.simulate_keystrokes("3"); // select the last desktop
        let last = fake.list_desktops().unwrap()[2].id.clone();
        fake.remove(&last).unwrap(); // gone behind our back
        v.update(cx, |v, _| v.reload());
        v.read_with(cx, |v, _| assert_eq!(v.desktop, 1));
        cx.simulate_keystrokes("down enter"); // must not panic on stale state
    }

    #[gpui::test]
    fn move_with_no_window_selected_explains(cx: &mut TestAppContext) {
        let (svc, _) = setup("nowin", 2);
        let (v, cx) = cx.add_window_view(|w, cx| OverviewView::new(svc, w, cx));
        cx.simulate_keystrokes("m");
        v.read_with(cx, |v, _| assert!(v.message.as_deref().unwrap().contains("Select a window")));
        let _ = DesktopId(String::new());
    }
}
