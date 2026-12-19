use crate::{
    input::LineInput,
    theme::{c, Theme},
    ui::{hint, kbd},
};
use chhondo_core::{build_items, rank, Command, Group, PaletteItem, Service};
use gpui::{
    div, prelude::*, px, Animation, AnimationExt, AnyElement, App, Context, FocusHandle, Focusable,
    FontWeight, KeyDownEvent, ScrollHandle, Window,
};
use std::{sync::Arc, time::Duration};

enum Mode {
    Search,
    Rename(chhondo_core::DesktopId, String),
    Confirm(Command, String),
}

pub struct PaletteView {
    service: Arc<Service>,
    input: LineInput,
    items: Vec<PaletteItem>,
    shown: Vec<usize>,
    selected: usize,
    mode: Mode,
    message: Option<String>,
    focus: FocusHandle,
    scroll: ScrollHandle,
}

impl PaletteView {
    pub fn new(service: Arc<Service>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let snap = service.snapshot().unwrap_or_default();
        let items = build_items(&snap.desktops, &snap.windows, &service.capabilities());
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // Like Raycast: clicking away dismisses.
        cx.observe_window_activation(window, |_, window, _| {
            if !window.is_window_active() {
                window.remove_window();
            }
        })
        .detach();
        let message = cx.try_global::<crate::app::StartupIssues>().and_then(|i| i.0.first().cloned());
        let mut me = Self {
            service,
            input: LineInput::default(),
            shown: vec![],
            items,
            selected: 0,
            mode: Mode::Search,
            message,
            focus,
            scroll: ScrollHandle::new(),
        };
        me.refilter();
        me
    }

    fn refilter(&mut self) {
        self.shown = rank(self.input.text(), &self.items);
        self.selected = 0;
        self.scroll.scroll_to_item(0);
    }

    fn move_selection(&mut self, delta: isize) {
        let n = self.shown.len() as isize;
        if n == 0 {
            return;
        }
        self.selected = ((self.selected as isize + delta).rem_euclid(n)) as usize;
    }

    fn run_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&ix) = self.shown.get(self.selected) else { return };
        let cmd = self.items[ix].command.clone();
        match cmd {
            Command::Rename(id) => {
                let current = self
                    .service
                    .snapshot()
                    .ok()
                    .and_then(|s| s.desktops.into_iter().find(|d| d.id == id))
                    .map(|d| d.name)
                    .unwrap_or_default();
                self.input = LineInput::with_text(&current);
                self.mode = Mode::Rename(id, self.items[ix].title.clone());
                self.message = None;
            }
            Command::Remove(_) => {
                self.input.clear();
                self.mode = Mode::Confirm(cmd, self.items[ix].title.clone());
                self.message = None;
            }
            Command::OpenOverview => {
                window.remove_window();
                crate::app::open_overview(cx);
            }
            Command::OpenSettings => {
                window.remove_window();
                crate::settings_view::open(cx);
            }
            other => match self.service.execute(&other) {
                Ok(()) => window.remove_window(),
                Err(m) => self.message = Some(m),
            },
        }
        cx.notify();
    }

    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let ctrl = k.modifiers.control || k.modifiers.platform;
        self.message = None;
        match (k.key.as_str(), ctrl) {
            ("escape", _) => {
                if matches!(self.mode, Mode::Search) {
                    window.remove_window();
                } else {
                    self.mode = Mode::Search;
                    self.input.clear();
                    self.refilter();
                }
            }
            ("enter", _) => match &self.mode {
                Mode::Search => return self.run_selected(window, cx),
                Mode::Rename(id, _) => {
                    let id = id.clone();
                    match self.service.rename(&id, self.input.text()) {
                        Ok(()) => window.remove_window(),
                        Err(m) => self.message = Some(m),
                    }
                }
                Mode::Confirm(cmd, _) => match self.service.execute(&cmd.clone()) {
                    Ok(()) => window.remove_window(),
                    Err(m) => {
                        self.message = Some(m);
                        self.mode = Mode::Search;
                    }
                },
            },
            ("down", _) | ("n", true) | ("j", true) if matches!(self.mode, Mode::Search) => self.move_selection(1),
            ("up", _) | ("p", true) | ("k", true) if matches!(self.mode, Mode::Search) => self.move_selection(-1),
            _ if matches!(self.mode, Mode::Confirm(..)) => {}
            ("backspace", true) => {
                self.input.backspace_word();
                self.after_edit();
            }
            ("backspace", false) => {
                self.input.backspace();
                self.after_edit();
            }
            ("delete", _) => {
                self.input.delete();
                self.after_edit();
            }
            ("left", _) => self.input.left(),
            ("right", _) => self.input.right(),
            ("home", _) => self.input.home(),
            ("end", _) => self.input.end(),
            ("v", true) => {
                if let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.input.insert(&t);
                    self.after_edit();
                }
            }
            _ if !ctrl && !k.modifiers.alt => {
                if let Some(ch) = &k.key_char {
                    self.input.insert(ch);
                    self.after_edit();
                }
            }
            _ => {}
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn after_edit(&mut self) {
        if matches!(self.mode, Mode::Search) {
            self.refilter();
        }
    }

    fn input_row(&self) -> AnyElement {
        let placeholder = match &self.mode {
            Mode::Search => "Search desktops, windows and actions".to_string(),
            Mode::Rename(_, t) => format!("Name for {t}"),
            Mode::Confirm(_, t) => t.clone(),
        };
        let confirm = matches!(self.mode, Mode::Confirm(..));
        let text = div().flex().items_center().text_size(px(Theme::FONT_INPUT)).text_color(c(Theme::TEXT));
        let text = if self.input.text().is_empty() {
            text.child(caret()).child(
                div().text_color(c(if confirm { Theme::DANGER } else { Theme::TEXT_SUBTLE })).child(placeholder),
            )
        } else {
            text.child(self.input.before_cursor().to_string()).child(caret()).child(self.input.after_cursor().to_string())
        };
        div()
            .h(px(54.))
            .px(px(18.))
            .flex()
            .items_center()
            .border_b_1()
            .border_color(c(Theme::BORDER))
            .child(text)
            .into_any_element()
    }

    fn list(&self) -> AnyElement {
        let mut rows: Vec<AnyElement> = vec![];
        let mut selected_child = 0usize;
        let mut last_group: Option<Group> = None;
        let grouped = self.input.text().trim().is_empty();
        for (pos, &ix) in self.shown.iter().enumerate() {
            let item = &self.items[ix];
            if grouped && last_group != Some(item.group) {
                last_group = Some(item.group);
                rows.push(group_label(match item.group {
                    Group::Desktops => "Desktops",
                    Group::Windows => "Windows",
                    Group::Actions => "Actions",
                }));
            }
            if pos == self.selected {
                selected_child = rows.len();
            }
            rows.push(row(item, pos == self.selected));
        }
        self.scroll.scroll_to_item(selected_child);
        if rows.is_empty() {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(Theme::FONT_BODY))
                .text_color(c(Theme::TEXT_SUBTLE))
                .child("No results")
                .into_any_element();
        }
        div()
            .id("palette-list")
            .flex_1()
            .min_h_0()
            .p(px(Theme::PAD_LIST))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .children(rows)
            .into_any_element()
    }

    fn footer(&self) -> AnyElement {
        let bar = div()
            .h(px(40.))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(14.))
            .border_t_1()
            .border_color(c(Theme::BORDER));
        if let Some(m) = &self.message {
            return bar.text_size(px(Theme::FONT_CAPTION)).text_color(c(Theme::DANGER)).child(m.clone()).into_any_element();
        }
        match &self.mode {
            Mode::Search => bar.child(hint("↵", "Open")).child(hint("↑↓", "Navigate")).child(hint("esc", "Close")),
            Mode::Rename(..) => bar.child(hint("↵", "Save name")).child(hint("esc", "Back")),
            Mode::Confirm(..) => bar.child(hint("↵", "Delete desktop")).child(hint("esc", "Cancel")),
        }
        .into_any_element()
    }
}

fn caret() -> AnyElement {
    div().w(px(1.5)).h(px(18.)).mr(px(1.)).rounded(px(1.)).bg(c(Theme::ACCENT)).into_any_element()
}

fn group_label(t: &str) -> AnyElement {
    div()
        .h(px(26.))
        .px(px(10.))
        .pt(px(6.))
        .text_size(px(Theme::FONT_LABEL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(c(Theme::TEXT_SUBTLE))
        .child(t.to_string())
        .into_any_element()
}

fn glyph_for(item: &PaletteItem) -> String {
    match (&item.group, &item.command) {
        (_, Command::Next) => "›".into(),
        (_, Command::Prev) => "‹".into(),
        (_, Command::OpenOverview) => "▦".into(),
        (_, Command::OpenSettings) => "⚙".into(),
        (_, Command::Create) => "+".into(),
        (_, Command::Rename(_)) => "R".into(),
        (_, Command::Remove(_)) => "×".into(),
        (Group::Windows, _) => item.subtitle.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default(),
        _ => item.title.chars().filter(|c| c.is_ascii_digit()).collect::<String>(),
    }
}

fn row(item: &PaletteItem, selected: bool) -> AnyElement {
    let glyph = glyph_for(item);
    let current = item.subtitle == "Current desktop";
    div()
        .h(px(44.))
        .flex_none()
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(12.))
        .rounded(px(Theme::RADIUS_ROW))
        .bg(c(if selected { Theme::SURFACE_SELECTED } else { Theme::BG }))
        .child(
            div()
                .size(px(26.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(Theme::RADIUS_ICON))
                .bg(c(Theme::CHIP))
                .text_size(px(Theme::FONT_CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c(if selected { Theme::ACCENT } else { Theme::TEXT_MUTED }))
                .child(glyph),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_baseline()
                .gap(px(10.))
                .child(div().truncate().text_size(px(Theme::FONT_BODY)).text_color(c(Theme::TEXT)).child(item.title.clone()))
                .child(
                    div()
                        .flex_none()
                        .truncate()
                        .max_w(px(220.))
                        .text_size(px(Theme::FONT_CAPTION))
                        .text_color(c(Theme::TEXT_SUBTLE))
                        .child(item.subtitle.clone()),
                ),
        )
        .children(if selected { Some(kbd("↵")) } else if current { Some(kbd("•")) } else { None })
        .into_any_element()
}

impl Focusable for PaletteView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl gpui::Render for PaletteView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("palette")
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
            .font_family(Theme::FONT)
            .child(self.input_row())
            .child(self.list())
            .child(self.footer())
            .with_animation(
                "palette-enter",
                Animation::new(Duration::from_millis(Theme::ENTER_MS)).with_easing(gpui::ease_out_quint()),
                |el, t| el.opacity(t),
            )
    }
}

#[cfg(test)]
impl PaletteView {
    fn top_title(&self) -> String {
        self.shown.first().map(|&i| self.items[i].title.clone()).unwrap_or_default()
    }
    fn is_renaming(&self) -> bool {
        matches!(self.mode, Mode::Rename(..))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chhondo_core::{DesktopBackend, FakeBackend};
    use gpui::TestAppContext;

    fn service(tag: &str, n: usize) -> (Arc<Service>, Arc<FakeBackend>) {
        let dir = std::env::temp_dir().join(format!("chhondo-pal-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fake = Arc::new(FakeBackend::new(n));
        (Arc::new(Service::new(fake.clone(), dir)), fake)
    }

    #[gpui::test]
    fn typing_filters_results(cx: &mut TestAppContext) {
        let (svc, _) = service("filter", 2);
        let (view, cx) = cx.add_window_view(|w, cx| PaletteView::new(svc, w, cx));
        cx.simulate_input("rena");
        view.read_with(cx, |v, _| assert_eq!(v.top_title(), "Rename current desktop"));
        cx.simulate_keystrokes("backspace backspace backspace backspace");
        view.read_with(cx, |v, _| assert_eq!(v.input.text(), ""));
    }

    #[gpui::test]
    fn rename_flow_saves_name(cx: &mut TestAppContext) {
        let (svc, _) = service("rename", 2);
        let (view, cx) = cx.add_window_view(|w, cx| PaletteView::new(svc.clone(), w, cx));
        cx.simulate_input("rename");
        cx.simulate_keystrokes("enter");
        view.read_with(cx, |v, _| assert!(v.is_renaming()));
        cx.simulate_input("Work");
        cx.simulate_keystrokes("enter");
        assert_eq!(svc.snapshot().unwrap().desktops[0].name, "Work");
    }

    #[gpui::test]
    fn delete_needs_confirmation_and_works(cx: &mut TestAppContext) {
        let (svc, fake) = service("delete", 2);
        let (_view, cx) = cx.add_window_view(|w, cx| PaletteView::new(svc, w, cx));
        cx.simulate_input("delete");
        cx.simulate_keystrokes("enter");
        assert_eq!(fake.list_desktops().unwrap().len(), 2, "first Enter only asks");
        cx.simulate_keystrokes("enter");
        assert_eq!(fake.list_desktops().unwrap().len(), 1);
    }

    #[gpui::test]
    fn escape_in_confirm_cancels_without_deleting(cx: &mut TestAppContext) {
        let (svc, fake) = service("cancel", 2);
        let (_view, cx) = cx.add_window_view(|w, cx| PaletteView::new(svc, w, cx));
        cx.simulate_input("delete");
        cx.simulate_keystrokes("enter escape");
        assert_eq!(fake.list_desktops().unwrap().len(), 2);
    }

    #[gpui::test]
    fn selection_wraps_and_switching_works(cx: &mut TestAppContext) {
        let (svc, fake) = service("select", 3);
        let (view, cx) = cx.add_window_view(|w, cx| PaletteView::new(svc, w, cx));
        cx.simulate_keystrokes("up");
        view.read_with(cx, |v, _| assert_eq!(v.selected, v.shown.len() - 1));
        cx.simulate_keystrokes("down down enter"); // Desktop 2
        assert!(fake.list_desktops().unwrap()[1].is_current);
    }
}
