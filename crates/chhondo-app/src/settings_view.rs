//! Settings: shortcuts (record-a-key) and start on login. Keyboard only.
use crate::{
    theme::{c, Theme},
    ui::{hint, kbd},
};
use chhondo_core::{from_key_event, Settings};
use gpui::{
    div, prelude::*, px, AnyElement, App, Context, FocusHandle, Focusable, FontWeight, KeyDownEvent, Window,
};
use std::rc::Rc;

/// What the view needs from the running app; replaced by a fake in tests.
pub trait Host {
    fn current(&self, cx: &App) -> Settings;
    fn commit(&self, cx: &mut App, s: Settings) -> Result<(), String>;
    fn pause_shortcuts(&self, cx: &mut App);
    fn resume_shortcuts(&self, cx: &mut App);
}

struct AppHost;
impl Host for AppHost {
    fn current(&self, cx: &App) -> Settings {
        crate::app::current_settings(cx)
    }
    fn commit(&self, cx: &mut App, s: Settings) -> Result<(), String> {
        crate::app::commit_settings(cx, s)
    }
    fn pause_shortcuts(&self, cx: &mut App) {
        crate::app::pause_shortcuts(cx)
    }
    fn resume_shortcuts(&self, cx: &mut App) {
        let s = crate::app::current_settings(cx);
        let _ = crate::app::apply_shortcuts(cx, &s);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Row {
    Palette,
    Overview,
    Next,
    Prev,
    Autostart,
}
const ROWS: [Row; 5] = [Row::Palette, Row::Overview, Row::Next, Row::Prev, Row::Autostart];

pub struct SettingsView {
    host: Rc<dyn Host>,
    settings: Settings,
    selected: usize,
    recording: bool,
    message: Option<String>,
    focus: FocusHandle,
}

pub fn open(cx: &mut App) {
    let opts = crate::app::popup_options(cx, 560., 420., 40.);
    cx.open_window(opts, |window, cx| cx.new(|cx| SettingsView::new(Rc::new(AppHost), window, cx))).detach_and_log_err(cx);
    cx.activate(true);
}

impl SettingsView {
    pub fn new(host: Rc<dyn Host>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let settings = host.current(cx);
        Self { host, settings, selected: 0, recording: false, message: None, focus }
    }

    fn label(row: Row) -> &'static str {
        match row {
            Row::Palette => "Open palette",
            Row::Overview => "Show overview",
            Row::Next => "Next desktop",
            Row::Prev => "Previous desktop",
            Row::Autostart => "Start on login",
        }
    }

    fn field<'a>(s: &'a mut Settings, row: Row) -> Option<&'a mut String> {
        match row {
            Row::Palette => Some(&mut s.palette_hotkey),
            Row::Overview => Some(&mut s.overview_hotkey),
            Row::Next => Some(&mut s.next_hotkey),
            Row::Prev => Some(&mut s.prev_hotkey),
            Row::Autostart => None,
        }
    }

    fn finish_recording(&mut self, cx: &mut Context<Self>) {
        self.recording = false;
        self.host.resume_shortcuts(cx);
    }

    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        self.message = None;
        let row = ROWS[self.selected];
        if self.recording {
            if k.key == "escape" {
                self.finish_recording(cx);
            } else if let Some(sc) = from_key_event(&k.key, k.modifiers.control, k.modifiers.alt, k.modifiers.shift, k.modifiers.platform) {
                let mut next = self.settings.clone();
                if let Some(f) = Self::field(&mut next, row) {
                    *f = sc.to_string();
                }
                self.finish_recording(cx);
                match self.host.commit(cx, next.clone()) {
                    Ok(()) => self.settings = next,
                    Err(m) => self.message = Some(m),
                }
            } else {
                self.message = Some("Hold Ctrl, Alt or Shift while pressing a key".into());
            }
        } else {
            match k.key.as_str() {
                "escape" => window.remove_window(),
                "down" => self.selected = (self.selected + 1) % ROWS.len(),
                "up" => self.selected = (self.selected + ROWS.len() - 1) % ROWS.len(),
                "enter" | "space" => {
                    if row == Row::Autostart {
                        let mut next = self.settings.clone();
                        next.autostart = !next.autostart;
                        match self.host.commit(cx, next.clone()) {
                            Ok(()) => self.settings = next,
                            Err(m) => self.message = Some(m),
                        }
                    } else {
                        self.recording = true;
                        self.host.pause_shortcuts(cx);
                    }
                }
                _ => {}
            }
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn value(&self, row: Row) -> AnyElement {
        match row {
            Row::Autostart => div()
                .text_size(px(Theme::FONT_CAPTION))
                .text_color(c(if self.settings.autostart { Theme::ACCENT } else { Theme::TEXT_SUBTLE }))
                .child(if self.settings.autostart { "On" } else { "Off" })
                .into_any_element(),
            _ => {
                let keys = match row {
                    Row::Palette => &self.settings.palette_hotkey,
                    Row::Overview => &self.settings.overview_hotkey,
                    Row::Next => &self.settings.next_hotkey,
                    _ => &self.settings.prev_hotkey,
                };
                div().flex().gap(px(4.)).children(keys.split('+').map(kbd)).into_any_element()
            }
        }
    }
}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl gpui::Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = ROWS.iter().enumerate().map(|(i, &row)| {
            let sel = i == self.selected;
            let recording_here = sel && self.recording;
            div()
                .h(px(44.))
                .px(px(12.))
                .flex()
                .items_center()
                .justify_between()
                .rounded(px(Theme::RADIUS_ROW))
                .bg(c(if sel { Theme::SURFACE_SELECTED } else { Theme::BG }))
                .child(div().text_size(px(Theme::FONT_BODY)).text_color(c(Theme::TEXT)).child(Self::label(row)))
                .child(if recording_here {
                    div().text_size(px(Theme::FONT_CAPTION)).text_color(c(Theme::ACCENT)).child("Press the new shortcut…").into_any_element()
                } else {
                    self.value(row)
                })
                .into_any_element()
        });
        div()
            .id("settings")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.on_key(ev, window, cx)))
            .size_full()
            .flex()
            .flex_col()
            .bg(c(Theme::BG))
            .border_1()
            .border_color(c(Theme::BORDER))
            .rounded(px(Theme::RADIUS_WINDOW))
            .overflow_hidden()
            .font_family("Segoe UI Variable Text")
            .child(
                div()
                    .h(px(54.))
                    .px(px(18.))
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(c(Theme::BORDER))
                    .text_size(px(Theme::FONT_BODY))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(Theme::TEXT))
                    .child("Settings"),
            )
            .child(div().flex_1().p(px(Theme::PAD_LIST)).flex().flex_col().children(rows).child(
                div()
                    .px(px(12.))
                    .pt(px(12.))
                    .text_size(px(Theme::FONT_CAPTION))
                    .text_color(c(Theme::TEXT_SUBTLE))
                    .child(format!("Jump to a desktop with {}+1 … 9", self.settings.switch_prefix)),
            ))
            .child(
                div()
                    .h(px(40.))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .border_t_1()
                    .border_color(c(Theme::BORDER))
                    .children(match &self.message {
                        Some(m) => vec![div().text_size(px(Theme::FONT_CAPTION)).text_color(c(Theme::DANGER)).child(m.clone()).into_any_element()],
                        None if self.recording => vec![hint("esc", "Cancel")],
                        None => vec![hint("↵", "Change"), hint("↑↓", "Navigate"), hint("esc", "Close")],
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use std::cell::RefCell;

    #[derive(Default)]
    struct FakeHost {
        committed: RefCell<Vec<Settings>>,
        paused: RefCell<i32>,
        fail_with: RefCell<Option<String>>,
    }
    impl Host for FakeHost {
        fn current(&self, _: &App) -> Settings {
            Settings::default()
        }
        fn commit(&self, _: &mut App, s: Settings) -> Result<(), String> {
            if let Some(m) = self.fail_with.borrow().clone() {
                return Err(m);
            }
            self.committed.borrow_mut().push(s);
            Ok(())
        }
        fn pause_shortcuts(&self, _: &mut App) {
            *self.paused.borrow_mut() += 1;
        }
        fn resume_shortcuts(&self, _: &mut App) {
            *self.paused.borrow_mut() -= 1;
        }
    }

    #[gpui::test]
    fn recording_a_shortcut_commits_it_and_resumes_hotkeys(cx: &mut TestAppContext) {
        let host = Rc::new(FakeHost::default());
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("enter");
        assert_eq!(*host.paused.borrow(), 1, "hotkeys paused while recording");
        cx.simulate_keystrokes("ctrl-shift-p");
        assert_eq!(*host.paused.borrow(), 0);
        assert_eq!(host.committed.borrow()[0].palette_hotkey, "Ctrl+Shift+P");
    }

    #[gpui::test]
    fn plain_key_is_rejected_while_recording(cx: &mut TestAppContext) {
        let host = Rc::new(FakeHost::default());
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("enter a");
        assert!(host.committed.borrow().is_empty());
        v.read_with(cx, |v, _| assert!(v.recording && v.message.is_some()));
    }

    #[gpui::test]
    fn failed_commit_shows_error_and_keeps_old_value(cx: &mut TestAppContext) {
        let host = Rc::new(FakeHost::default());
        *host.fail_with.borrow_mut() = Some("Open palette: Shortcut is already in use".into());
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("enter ctrl-alt-x");
        v.read_with(cx, |v, _| {
            assert_eq!(v.settings.palette_hotkey, "Alt+Space");
            assert!(v.message.as_deref().unwrap().contains("already in use"));
        });
    }

    #[gpui::test]
    fn escape_cancels_recording_without_changes(cx: &mut TestAppContext) {
        let host = Rc::new(FakeHost::default());
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("enter escape");
        assert_eq!(*host.paused.borrow(), 0);
        assert!(host.committed.borrow().is_empty());
    }

    #[gpui::test]
    fn autostart_toggles_with_enter_on_its_row(cx: &mut TestAppContext) {
        let host = Rc::new(FakeHost::default());
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("up enter"); // wraps to the last row
        assert!(host.committed.borrow()[0].autostart);
    }
}
