//! Settings: a key for each desktop, desktop management, global shortcuts, start on login. Keyboard only.
use crate::{
    input::LineInput,
    theme::{c, Theme},
    ui::{hint, icon, kbd},
};
use chhondo_core::ports::{build as build_ports, counts};
use chhondo_core::{display_name, from_key_event, Command, Desktop, Listener, PortRow, PortState, Service, Settings, Snapshot, ThemeMode};
use gpui::{
    div, prelude::*, px, Animation, AnimationExt, AnyElement, App, Context, FocusHandle, Focusable, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent,
    ScrollHandle, Window,
};
use std::{rc::Rc, sync::Arc};

pub trait Host {
    fn current(&self, cx: &App) -> Settings;
    fn commit(&self, cx: &mut App, s: Settings) -> Result<(), String>;
    fn pause_shortcuts(&self, cx: &mut App);
    fn resume_shortcuts(&self, cx: &mut App);
    fn service(&self, cx: &App) -> Arc<Service>;
    fn listeners(&self) -> Result<Vec<Listener>, String>;
    fn close_program(&self, pid: u32) -> Result<(), String>;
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
        crate::app::apply_shortcuts(cx, &s);
    }
    fn service(&self, cx: &App) -> Arc<Service> {
        crate::app::service(cx)
    }
    fn listeners(&self) -> Result<Vec<Listener>, String> {
        if std::env::var_os("CHHONDO_DEMO").is_some() {
            return Ok(demo_listeners());
        }
        chhondo_platform::ports::list()
    }
    fn close_program(&self, pid: u32) -> Result<(), String> {
        if std::env::var_os("CHHONDO_DEMO").is_some() {
            return Ok(());
        }
        chhondo_platform::ports::kill(pid)
    }
}

/// Pretend listeners for screenshots (`CHHONDO_DEMO=1`), so nothing real is shown or closed.
fn demo_listeners() -> Vec<Listener> {
    let e = |port, name: &str, pid| Listener { port, pid, name: name.into(), address: "127.0.0.1".into() };
    vec![
        e(3000, "node.exe", 14208),
        e(5173, "node.exe", 9876),
        e(5432, "postgres.exe", 5120),
        e(8000, "python.exe", 7712),
        e(8080, "main.exe", 3304),
        e(27017, "mongod.exe", 4410),
        e(135, "svchost.exe", 1184),
        e(9229, "node.exe", 14208),
        e(44460, "com.docker.backend.exe", 6640),
    ]
}

#[derive(Clone, PartialEq, Debug)]
enum Row {
    Desktop(usize),
    /// A saved key whose desktop no longer exists (desktop id).
    Orphan(String),
    Palette,
    Overview,
    Next,
    Prev,
    Autostart,
    Theme,
    Port(usize),
}

enum Mode {
    Browse,
    Recording,
    Rename(LineInput),
    ConfirmDelete,
    Search(LineInput),
    ConfirmClose,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tab {
    Desktops,
    Shortcuts,
    General,
    Ports,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Desktops, Tab::Shortcuts, Tab::General, Tab::Ports];
    fn title(self) -> &'static str {
        match self {
            Tab::Desktops => "Desktops",
            Tab::Shortcuts => "Shortcuts",
            Tab::General => "General",
            Tab::Ports => "Ports",
        }
    }
    fn help(self) -> &'static str {
        match self {
            Tab::Desktops => "Select a desktop and press Enter to give it a shortcut. Drag a row to rearrange.",
            Tab::Shortcuts => "These work anywhere, even when this window is closed.",
            Tab::General => "Changes save automatically. Press Enter on Theme to switch between System, Light and Dark.",
            Tab::Ports => "",
        }
    }
    fn next(self, by: isize) -> Tab {
        let i = Tab::ALL.iter().position(|t| *t == self).unwrap_or(0) as isize;
        Tab::ALL[(i + by).rem_euclid(Tab::ALL.len() as isize) as usize]
    }
}

#[derive(Clone)]
struct DraggedDesktop {
    index: usize,
    name: String,
}

struct DragGhost(String);

impl gpui::Render for DragGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .pl(px(8.))
            .pr(px(14.))
            .h(px(36.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(Theme::RADIUS_ROW))
            .bg(c(Theme::surface_selected()))
            .border_1()
            .border_color(c(Theme::accent()))
            .shadow_lg()
            .cursor_grabbing()
            .font_family(Theme::FONT)
            .text_size(px(Theme::FONT_BODY))
            .text_color(c(Theme::text()))
            .child(icon("grip-vertical", 15., Theme::text_muted()))
            .child(self.0.clone())
            .with_animation(
                "drag-ghost-enter",
                Animation::new(std::time::Duration::from_millis(Theme::ENTER_MS)).with_easing(gpui::ease_out_quint()),
                |el, t| el.opacity(t),
            )
    }
}

pub struct SettingsView {
    host: Rc<dyn Host>,
    service: Arc<Service>,
    settings: Settings,
    snap: Snapshot,
    tab: Tab,
    listeners: Vec<Listener>,
    /// `build_ports(listeners)`, rebuilt only when the listeners change, not on every key press or render.
    port_rows: Vec<PortRow>,
    state_filter: Option<PortState>,
    filter: String,
    selected: usize,
    mode: Mode,
    message: Option<String>,
    focus: FocusHandle,
    scroll: ScrollHandle,
}

pub fn window_options(cx: &App) -> gpui::WindowOptions {
    let bounds = gpui::Bounds::centered(None, gpui::size(px(620.), px(440.)), cx);
    gpui::WindowOptions {
        window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
        titlebar: Some(gpui::TitlebarOptions { title: Some("Chhondo Settings".into()), ..Default::default() }),
        kind: gpui::WindowKind::Normal,
        is_resizable: false,
        focus: true,
        show: true,
        ..Default::default()
    }
}

pub fn create(page: Option<&str>, window: &mut Window, cx: &mut Context<SettingsView>) -> SettingsView {
    let mut view = SettingsView::new(Rc::new(AppHost), window, cx);
    match page {
        Some("shortcuts") => view.set_tab(Tab::Shortcuts),
        Some("general") => view.set_tab(Tab::General),
        Some("ports") => view.set_tab(Tab::Ports),
        _ => {}
    }
    view
}

impl SettingsView {
    pub fn new(host: Rc<dyn Host>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let service = host.service(cx);
        let settings = host.current(cx);
        let snap = service.snapshot().unwrap_or_default();
        if cx.try_global::<crate::app::Generation>().is_some() {
            cx.observe_global::<crate::app::Generation>(|this, cx| {
                this.reload();
                cx.notify();
            })
            .detach();
            // Poll the OS only while this window is in front on the Ports tab, and redraw only if the list changed.
            cx.spawn_in(window, async move |this, cx| loop {
                cx.background_executor().timer(std::time::Duration::from_secs(3)).await;
                let alive = this.update_in(cx, |t, window, cx| {
                    if t.tab == Tab::Ports && matches!(t.mode, Mode::Browse) && window.is_window_active() && t.refresh_ports() {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            })
            .detach();
        }
        Self { host, service, settings, snap, tab: Tab::Desktops, listeners: vec![], port_rows: vec![], state_filter: None, filter: String::new(), selected: 0, mode: Mode::Browse, message: None, focus, scroll: ScrollHandle::new() }
    }

    fn set_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.selected = 0;
        self.mode = Mode::Browse;
        self.message = None;
        if tab == Tab::Ports {
            self.refresh_ports();
            self.selected = 0; // refresh keeps the old selection; a new tab starts at the top
        }
    }

    /// Re-reads the open ports. Returns true when something changed, so callers can skip a redraw.
    fn refresh_ports(&mut self) -> bool {
        let keep = match self.selected_row() {
            Row::Port(i) => self.visible_ports().get(i).map(|p| p.port),
            _ => None,
        };
        let mut changed = false;
        match self.host.listeners() {
            Ok(v) if v != self.listeners => {
                self.port_rows = build_ports(&v);
                self.listeners = v;
                changed = true;
            }
            Ok(_) => {}
            Err(m) => {
                self.message = Some(m);
                changed = true;
            }
        }
        if let Some(k) = keep {
            if let Some(i) = self.visible_ports().iter().position(|p| p.port == k) {
                self.selected = i;
            }
        }
        let n = self.rows().len();
        self.selected = self.selected.min(n.saturating_sub(1));
        changed
    }

    fn port_matches(&self, p: &PortRow) -> bool {
        p.matches(&self.filter) && self.state_filter.is_none_or(|f| f == p.state)
    }

    fn visible_ports(&self) -> Vec<PortRow> {
        self.port_rows.iter().filter(|p| self.port_matches(p)).cloned().collect()
    }

    fn toggle_state_filter(&mut self, f: PortState) {
        self.state_filter = if self.state_filter == Some(f) { None } else { Some(f) };
        self.selected = 0;
    }

    fn reload(&mut self) {
        if let Ok(s) = self.service.snapshot() {
            self.snap = s;
        }
        let n = self.rows().len();
        self.selected = self.selected.min(n.saturating_sub(1));
    }

    fn rows(&self) -> Vec<Row> {
        match self.tab {
            Tab::Desktops => {
                let mut v: Vec<Row> = (0..self.snap.desktops.len()).map(Row::Desktop).collect();
                for (id, _) in self.settings.orphaned_keys(&self.snap.desktops) {
                    v.push(Row::Orphan(id));
                }
                v
            }
            Tab::Shortcuts => vec![Row::Palette, Row::Overview, Row::Next, Row::Prev],
            Tab::General => vec![Row::Autostart, Row::Theme],
            Tab::Ports => (0..self.port_rows.iter().filter(|p| self.port_matches(p)).count()).map(Row::Port).collect(),
        }
    }

    fn selected_row(&self) -> Row {
        self.rows().get(self.selected).cloned().unwrap_or(Row::Autostart)
    }

    fn desktop(&self, i: usize) -> Option<&Desktop> {
        self.snap.desktops.get(i)
    }

    fn apply(&mut self, cx: &mut Context<Self>, next: Settings) {
        match self.host.commit(cx, next.clone()) {
            Ok(()) => self.settings = next,
            Err(m) => self.message = Some(m),
        }
    }

    fn finish_recording(&mut self, cx: &mut Context<Self>) {
        self.mode = Mode::Browse;
        self.host.resume_shortcuts(cx);
    }

    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let key = k.key.as_str();
        self.message = None;
        let row = self.selected_row();
        match &mut self.mode {
            Mode::Recording => {
                if key == "escape" {
                    self.finish_recording(cx);
                } else if let Some(sc) = from_key_event(key, k.modifiers.control, k.modifiers.alt, k.modifiers.shift, k.modifiers.platform) {
                    let mut next = self.settings.clone();
                    let keys = sc.to_string();
                    match &row {
                        Row::Desktop(i) => {
                            if let Some(d) = self.snap.desktops.get(*i) {
                                next.desktop_keys.insert(d.id.0.clone(), keys);
                            }
                        }
                        Row::Palette => next.palette_hotkey = keys,
                        Row::Overview => next.overview_hotkey = keys,
                        Row::Next => next.next_hotkey = keys,
                        Row::Prev => next.prev_hotkey = keys,
                        _ => {}
                    }
                    self.finish_recording(cx);
                    self.apply(cx, next);
                } else {
                    self.message = Some("Include Ctrl, Alt or Shift in the shortcut".into());
                }
            }
            Mode::Rename(input) => match key {
                "escape" => self.mode = Mode::Browse,
                "enter" => {
                    let name = input.text().to_string();
                    if let Row::Desktop(i) = row {
                        if let Some(id) = self.desktop(i).map(|d| d.id.clone()) {
                            if let Err(m) = self.service.rename(&id, &name) {
                                self.message = Some(m);
                            }
                        }
                    }
                    self.mode = Mode::Browse;
                    self.reload();
                }
                "backspace" if k.modifiers.control => input.backspace_word(),
                "backspace" => input.backspace(),
                "delete" => input.delete(),
                "left" => input.left(),
                "right" => input.right(),
                "home" => input.home(),
                "end" => input.end(),
                _ => {
                    if let (Some(ch), false) = (&k.key_char, k.modifiers.control) {
                        input.insert(ch);
                    }
                }
            },
            Mode::ConfirmDelete => {
                if key == "enter" {
                    if let Row::Desktop(i) = row {
                        if let Some(id) = self.desktop(i).map(|d| d.id.clone()) {
                            match self.service.execute(&Command::Remove(id.clone())) {
                                Ok(()) => {
                                    let mut next = self.settings.clone();
                                    if next.desktop_keys.remove(&id.0).is_some() {
                                        self.apply(cx, next);
                                    }
                                }
                                Err(m) => self.message = Some(m),
                            }
                        }
                    }
                }
                self.mode = Mode::Browse;
                self.reload();
            }
            Mode::Search(input) => {
                match key {
                    "escape" => {
                        self.filter.clear();
                        self.mode = Mode::Browse;
                    }
                    "enter" | "down" | "up" => self.mode = Mode::Browse,
                    "backspace" if k.modifiers.control => input.backspace_word(),
                    "backspace" => input.backspace(),
                    "delete" => input.delete(),
                    "left" => input.left(),
                    "right" => input.right(),
                    "home" => input.home(),
                    "end" => input.end(),
                    _ => {
                        if let (Some(ch), false) = (&k.key_char, k.modifiers.control) {
                            input.insert(ch);
                        }
                    }
                }
                if let Mode::Search(input) = &self.mode {
                    self.filter = input.text().to_string();
                }
                self.selected = 0;
            }
            Mode::ConfirmClose => {
                if key == "enter" {
                    if let Row::Port(i) = row {
                        let pid = self.visible_ports().get(i).and_then(|p| p.process.as_ref().map(|(_, pid)| *pid));
                        if let Some(pid) = pid {
                            if let Err(m) = self.host.close_program(pid) {
                                self.message = Some(m);
                            }
                        }
                    }
                }
                self.mode = Mode::Browse;
                self.refresh_ports();
            }
            Mode::Browse => {
                let n = self.rows().len().max(1);
                match key {
                    "escape" => window.remove_window(),
                    "down" if k.modifiers.shift => self.act_move(1),
                    "up" if k.modifiers.shift => self.act_move(-1),
                    "down" => self.selected = (self.selected + 1) % n,
                    "up" => self.selected = (self.selected + n - 1) % n,
                    "tab" | "right" => self.set_tab(self.tab.next(if k.modifiers.shift { -1 } else { 1 })),
                    "left" => self.set_tab(self.tab.next(-1)),
                    "1" => self.set_tab(Tab::Desktops),
                    "2" => self.set_tab(Tab::Shortcuts),
                    "3" => self.set_tab(Tab::General),
                    "4" => self.set_tab(Tab::Ports),
                    "enter" | "space" => self.act_primary(cx),
                    "backspace" => self.act_clear(cx),
                    "r" if self.tab == Tab::Ports => {
                        self.refresh_ports();
                    }
                    "f" if self.tab == Tab::Ports => self.toggle_state_filter(PortState::Free),
                    "u" if self.tab == Tab::Ports => self.toggle_state_filter(PortState::InUse),
                    "s" if self.tab == Tab::Ports => self.toggle_state_filter(PortState::System),
                    "/" if self.tab == Tab::Ports => self.mode = Mode::Search(LineInput::with_text(&self.filter)),
                    "r" => self.act_rename(),
                    "n" => self.act_new(),
                    "delete" => self.act_delete(),
                    _ => {}
                }
            }
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn act_primary(&mut self, cx: &mut Context<Self>) {
        match self.selected_row() {
            Row::Autostart | Row::Theme if self.tab != Tab::General => {}
            Row::Theme => {
                let mut next = self.settings.clone();
                next.theme = next.theme.next();
                self.apply(cx, next);
            }
            Row::Port(_) => {}
            Row::Autostart => {
                let mut next = self.settings.clone();
                next.autostart = !next.autostart;
                self.apply(cx, next);
            }
            Row::Orphan(_) => {}
            _ => {
                self.mode = Mode::Recording;
                self.host.pause_shortcuts(cx);
            }
        }
    }

    /// Clear a desktop's custom key (it falls back to Ctrl+Alt+N), or drop a leftover key.
    fn act_clear(&mut self, cx: &mut Context<Self>) {
        let id = match self.selected_row() {
            Row::Desktop(i) => self.desktop(i).map(|d| d.id.0.clone()),
            Row::Orphan(id) => Some(id),
            _ => None,
        };
        if let Some(id) = id {
            let mut next = self.settings.clone();
            if next.desktop_keys.remove(&id).is_some() {
                self.apply(cx, next);
            }
        }
    }

    fn act_rename(&mut self) {
        if let Row::Desktop(i) = self.selected_row() {
            let name = self.desktop(i).map(|d| d.name.clone()).unwrap_or_default();
            self.mode = Mode::Rename(LineInput::with_text(&name));
        }
    }

    fn act_new(&mut self) {
        if self.tab != Tab::Desktops {
            return;
        }
        if self.service.capabilities().can_create {
            match self.service.backend().create() {
                Ok(_) => {
                    self.reload();
                    self.selected = self.snap.desktops.len().saturating_sub(1);
                }
                Err(e) => self.message = Some(e.to_string()),
            }
        } else {
            self.message = Some("Can't create desktops on this system".into());
        }
    }

    fn act_move(&mut self, delta: isize) {
        if let Row::Desktop(i) = self.selected_row() {
            let to = i as isize + delta;
            if to >= 0 {
                self.move_desktop(i, to as usize);
            }
        }
    }

    fn move_desktop(&mut self, from: usize, to: usize) {
        if from == to || to >= self.snap.desktops.len() {
            return;
        }
        let Some(id) = self.desktop(from).map(|d| d.id.clone()) else { return };
        if !self.service.backend().can_reorder() {
            self.message = Some("Can't rearrange desktops on this system".into());
            return;
        }
        match self.service.backend().move_desktop(&id, to) {
            Ok(()) => {
                self.reload();
                self.selected = to;
            }
            Err(e) => self.message = Some(e.to_string()),
        }
    }

    fn act_delete(&mut self) {
        if let Row::Port(i) = self.selected_row() {
            match self.visible_ports().get(i).map(|p| p.state) {
                Some(PortState::System) => self.message = Some("Windows needs this program. It can't be closed from here.".into()),
                Some(PortState::InUse) => self.mode = Mode::ConfirmClose,
                Some(PortState::Free) => self.message = Some("Nothing is using this port".into()),
                None => {}
            }
            return;
        }
        if let Row::Desktop(_) = self.selected_row() {
            if !self.service.capabilities().can_remove {
                self.message = Some("Can't delete desktops on this system".into());
            } else if self.snap.desktops.len() <= 1 {
                self.message = Some("Can't delete your only desktop".into());
            } else {
                self.mode = Mode::ConfirmDelete;
            }
        }
    }

    fn key_chips(keys: &str, color: u32) -> AnyElement {
        div()
            .flex()
            .gap(px(4.))
            .text_color(c(color))
            .children(keys.split('+').map(kbd))
            .into_any_element()
    }

    fn row_view(&self, i: usize, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let sel = i == self.selected;
        let recording = sel && matches!(self.mode, Mode::Recording);
        let base = div()
            .id(("row", i))
            .debug_selector(|| format!("row-{i}"))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    if matches!(this.mode, Mode::Browse) {
                        this.selected = i;
                        this.message = None;
                        if ev.click_count >= 2 {
                            this.act_primary(cx);
                        }
                        cx.notify();
                    }
                }),
            )
            .h(px(Theme::ROW_H))
            .flex_none()
            .px(px(Theme::SURFACE_PAD))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .rounded(px(Theme::RADIUS_ROW))
            .bg(c(if sel { Theme::surface_selected() } else { Theme::bg() }));
        let label = |t: String| div().flex_1().min_w_0().truncate().text_size(px(Theme::FONT_BODY)).text_color(c(Theme::text())).child(t);
        let pressing = || {
            div().text_size(px(Theme::FONT_CAPTION)).text_color(c(Theme::accent())).child("Press a shortcut").into_any_element()
        };
        match row {
            Row::Desktop(di) => {
                let Some(d) = self.desktop(*di) else { return base.into_any_element() };
                let di_copy = *di;
                let base = base
                    .cursor_grab()
                    .border_t_2()
                    .border_color(c(Theme::bg()))
                    .on_drag(DraggedDesktop { index: di_copy, name: display_name(d) }, |dragged, _, _, cx| {
                        let name = dragged.name.clone();
                        cx.new(|_| DragGhost(name))
                    })
                    .drag_over::<DraggedDesktop>(|style, _, _, _| style.bg(c(Theme::surface_hover())).border_color(c(Theme::accent())))
                    .on_drop(cx.listener(move |this, dragged: &DraggedDesktop, _, cx| {
                        if matches!(this.mode, Mode::Browse) {
                            this.move_desktop(dragged.index, di_copy);
                            cx.notify();
                        }
                    }));
                let renaming = match (&self.mode, sel) {
                    (Mode::Rename(input), true) => Some(input),
                    _ => None,
                };
                let name: AnyElement = match renaming {
                    Some(input) => div()
                        .flex()
                        .items_center()
                        .child(input.before_cursor().to_string())
                        .child(div().w(px(1.5)).h(px(16.)).bg(c(Theme::accent())))
                        .child(input.after_cursor().to_string())
                        .into_any_element(),
                    None => div().truncate().child(display_name(d)).into_any_element(),
                };
                let key: AnyElement = if recording {
                    pressing()
                } else if let Some(k) = self.settings.custom_key(&d.id) {
                    Self::key_chips(k, Theme::accent())
                } else if let Some(k) = self.settings.default_key(d.index) {
                    if self.settings.all_bindings(&self.snap.desktops).iter().any(|b| b.is_default && b.keys == k) {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(div().text_size(px(Theme::FONT_LABEL)).text_color(c(Theme::text_subtle())).child("Default"))
                            .child(Self::key_chips(&k, Theme::text_muted()))
                            .into_any_element()
                    } else {
                        div().text_size(px(Theme::FONT_CAPTION)).text_color(c(Theme::text_subtle())).child("No shortcut").into_any_element()
                    }
                } else {
                    div().text_size(px(Theme::FONT_CAPTION)).text_color(c(Theme::text_subtle())).child("No shortcut").into_any_element()
                };
                base.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(div().ml(px(-4.)).mr(px(-4.)).child(icon("grip-vertical", 14., Theme::text_subtle())))
                        .child(
                            div()
                                .size(px(24.))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(Theme::RADIUS_ICON))
                                .bg(c(Theme::chip()))
                                .text_size(px(Theme::FONT_CAPTION))
                                .text_color(c(if d.is_current { Theme::accent() } else { Theme::text_muted() }))
                                .child((di + 1).to_string()),
                        )
                        .child(div().min_w_0().text_size(px(Theme::FONT_BODY)).text_color(c(Theme::text())).child(name))
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(Theme::FONT_LABEL))
                                .text_color(c(Theme::text_subtle()))
                                .child(if d.is_current { "Current" } else { "" }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(div().w(px(Theme::ROW_ACTIONS_W)).flex().items_center().justify_end().gap(px(4.)).children(if sel && matches!(self.mode, Mode::Browse) {
                            vec![
                                Self::icon_button("act-rename", i, "pencil", cx, |t| t.act_rename()),
                                Self::icon_button("act-up", i, "arrow-up", cx, |t| t.act_move(-1)),
                                Self::icon_button("act-down", i, "arrow-down", cx, |t| t.act_move(1)),
                                Self::icon_button("act-delete", i, "trash-2", cx, |t| t.act_delete()),
                            ]
                        } else {
                            vec![]
                        }))
                        .child(key),
                )
                .into_any_element()
            }
            Row::Orphan(id) => {
                let keys = self.settings.desktop_keys.get(id).cloned().unwrap_or_default();
                base.child(label("Deleted desktop".to_string()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(div().text_size(px(Theme::FONT_LABEL)).text_color(c(Theme::text_subtle())).child("Unused"))
                            .child(Self::key_chips(&keys, Theme::text_muted())),
                    )
                    .into_any_element()
            }
            Row::Port(pi) => {
                let Some(p) = self.visible_ports().get(*pi).cloned() else { return base.into_any_element() };
                let color = Self::state_color(p.state);
                let action: AnyElement = if sel && matches!(self.mode, Mode::Browse) && p.state == PortState::InUse {
                    Self::icon_button("act-close", i, "x", cx, |t| t.act_delete())
                } else {
                    div().size(px(28.)).flex_none().into_any_element()
                };
                let (name, pid) = match &p.process {
                    Some((n, pid)) => (n.clone(), pid.to_string()),
                    None => (String::new(), String::new()),
                };
                base.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(div().size(px(8.)).flex_none().rounded_full().bg(c(color)))
                        .child(div().w(px(52.)).flex_none().text_size(px(Theme::FONT_BODY)).font_weight(FontWeight::MEDIUM).text_color(c(Theme::text())).child(p.port.to_string()))
                        .child(div().w(px(110.)).flex_none().truncate().text_size(px(Theme::FONT_CAPTION)).text_color(c(Theme::text_muted())).child(p.label.clone()))
                        .child(div().flex_1().min_w_0().truncate().text_size(px(Theme::FONT_BODY)).text_color(c(Theme::text())).child(name))
                        .child(div().flex_none().text_size(px(Theme::FONT_LABEL)).text_color(c(Theme::text_subtle())).child(pid)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .w(px(52.))
                                .h(px(22.))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(c(Theme::chip()))
                                .text_size(px(Theme::FONT_LABEL))
                                .text_color(c(color))
                                .child(p.state.label()),
                        )
                        .child(action),
                )
                .into_any_element()
            }
            Row::Autostart => base
                .child(label("Start on login".to_string()))
                .child(
                    div()
                        .text_size(px(Theme::FONT_CAPTION))
                        .text_color(c(if self.settings.autostart { Theme::accent() } else { Theme::text_subtle() }))
                        .child(if self.settings.autostart { "On" } else { "Off" }),
                )
                .into_any_element(),
            Row::Theme => {
                let segment = |n: usize, mode: ThemeMode| {
                    let on = self.settings.theme == mode;
                    div()
                        .id(("theme-mode", n))
                        .cursor_pointer()
                        .h(px(24.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .rounded(px(Theme::RADIUS_ICON))
                        .text_size(px(Theme::FONT_CAPTION))
                        .font_weight(if on { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                        .text_color(c(if on { Theme::text() } else { Theme::text_subtle() }))
                        .bg(c(if on { Theme::bg() } else { Theme::chip() }))
                        .when(on, |d| d.border_1().border_color(c(Theme::accent())))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                if matches!(this.mode, Mode::Browse) {
                                    let mut next = this.settings.clone();
                                    next.theme = mode;
                                    this.apply(cx, next);
                                    cx.notify();
                                }
                                cx.stop_propagation();
                            }),
                        )
                        .child(mode.label())
                };
                base.child(label("Theme".to_string()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .p(px(2.))
                            .rounded(px(Theme::RADIUS_ROW))
                            .bg(c(Theme::chip()))
                            .children(ThemeMode::ALL.iter().enumerate().map(|(n, m)| segment(n, *m))),
                    )
                    .into_any_element()
            }
            other => {
                let (name, keys) = match other {
                    Row::Palette => ("Search desktops", &self.settings.palette_hotkey),
                    Row::Overview => ("Open settings", &self.settings.overview_hotkey),
                    Row::Next => ("Next desktop", &self.settings.next_hotkey),
                    _ => ("Previous desktop", &self.settings.prev_hotkey),
                };
                base.child(label(name.to_string()))
                    .child(if recording { pressing() } else { Self::key_chips(keys, Theme::text_muted()) })
                    .into_any_element()
            }
        }
    }

    fn button(
        id: &'static str,
        key: &str,
        label: &str,
        cx: &mut Context<Self>,
        f: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        div()
            .id(id)
            .cursor_pointer()
            .h(px(28.))
            .px(px(Theme::SURFACE_PAD))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(Theme::RADIUS_ROW))
            .hover(|s| s.bg(c(Theme::surface_selected())))
            .text_size(px(Theme::FONT_CAPTION))
            .text_color(c(Theme::text_muted()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    if matches!(this.mode, Mode::Browse) {
                        this.message = None;
                        f(this, cx);
                        cx.notify();
                    }
                }),
            )
            .child(icon(key, 14., Theme::text_muted()))
            .child(label.to_string())
            .into_any_element()
    }

    fn icon_button(
        id: &'static str,
        i: usize,
        name: &str,
        cx: &mut Context<Self>,
        f: impl Fn(&mut Self) + 'static,
    ) -> AnyElement {
        div()
            .id((id, i))
            .cursor_pointer()
            .size(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(Theme::RADIUS_ROW))
            .hover(|s| s.bg(c(Theme::chip())))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    if matches!(this.mode, Mode::Browse) {
                        this.selected = i;
                        this.message = None;
                        f(this);
                        cx.notify();
                    }
                    cx.stop_propagation();
                }),
            )
            .child(icon(name, 15., Theme::text_muted()))
            .into_any_element()
    }

    fn state_color(s: PortState) -> u32 {
        match s {
            PortState::Free => Theme::free(),
            PortState::InUse => Theme::busy(),
            PortState::System => Theme::system(),
        }
    }

    fn state_chips(&self, cx: &mut Context<Self>) -> AnyElement {
        let n = counts(&self.port_rows);
        let chip = |id: &'static str, state: PortState, count: usize, cx: &mut Context<Self>| {
            let on = self.state_filter == Some(state);
            div()
                .id(id)
                .cursor_pointer()
                .h(px(28.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(Theme::RADIUS_ROW))
                .text_size(px(Theme::FONT_CAPTION))
                .text_color(c(if on { Theme::text() } else { Theme::text_muted() }))
                .bg(c(if on { Theme::surface_selected() } else { Theme::bg() }))
                .hover(|s| s.bg(c(Theme::surface_selected())))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        if matches!(this.mode, Mode::Browse) {
                            this.toggle_state_filter(state);
                            cx.notify();
                        }
                    }),
                )
                .child(div().size(px(7.)).rounded_full().bg(c(Self::state_color(state))))
                .child(format!("{} {}", state.label(), count))
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(chip("chip-free", PortState::Free, n.free, cx))
            .child(chip("chip-busy", PortState::InUse, n.in_use, cx))
            .child(chip("chip-system", PortState::System, n.system, cx))
            .into_any_element()
    }

    fn search_box(&self, cx: &mut Context<Self>) -> AnyElement {
        let typing = match &self.mode {
            Mode::Search(input) => Some(input),
            _ => None,
        };
        let content: AnyElement = match typing {
            Some(input) => div()
                .flex()
                .items_center()
                .text_color(c(Theme::text()))
                .child(input.before_cursor().to_string())
                .child(div().w(px(1.5)).h(px(16.)).bg(c(Theme::accent())))
                .child(input.after_cursor().to_string())
                .into_any_element(),
            None if self.filter.is_empty() => div().text_color(c(Theme::text_subtle())).child("Search by port or program").into_any_element(),
            None => div().text_color(c(Theme::text())).child(self.filter.clone()).into_any_element(),
        };
                div()
            .id("port-search")
            .flex_none()
            .h(px(36.))
            .px(px(Theme::SURFACE_PAD))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(Theme::RADIUS_ROW))
            .border_1()
            .border_color(c(if typing.is_some() { Theme::accent() } else { Theme::border() }))
            .text_size(px(Theme::FONT_BODY))
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    if matches!(this.mode, Mode::Browse) {
                        this.mode = Mode::Search(LineInput::with_text(&this.filter));
                        cx.notify();
                    }
                }),
            )
            .child(icon("search", 15., Theme::text_muted()))
            .child(div().flex_1().min_w_0().child(content))
            .into_any_element()
    }

    fn footer(&self, cx: &mut Context<Self>) -> AnyElement {
        let bar = div().h(px(Theme::BAR_H)).flex_none().pl(px(Theme::INSET)).pr(px(Theme::EDGE)).flex().items_center().gap(px(16.)).border_t_1().border_color(c(Theme::border()));
        if let Some(m) = &self.message {
            return bar.text_size(px(Theme::FONT_CAPTION)).text_color(c(Theme::danger())).child(m.clone()).into_any_element();
        }
        match &self.mode {
            Mode::Recording => bar.child(hint("esc", "Cancel")),
            Mode::Search(_) => bar.child(div().flex_1()).child(hint("↵", "Done")).child(hint("esc", "Clear")),
            Mode::ConfirmClose => bar
                .child(div().text_size(px(Theme::FONT_CAPTION)).text_color(c(Theme::danger())).child(match self.selected_row() {
                    Row::Port(i) => match self.visible_ports().get(i) {
                        Some(p) => format!("Close {}? It stops right away and unsaved work is lost.", p.process.as_ref().map(|(n, _)| n.as_str()).unwrap_or("this program")),
                        None => "Close this program?".to_string(),
                    },
                    _ => String::new(),
                }))
                .child(div().flex_1())
                .child(hint("↵", "Close it"))
                .child(hint("esc", "Cancel")),
            Mode::Rename(_) => bar.child(hint("↵", "Save name")).child(hint("esc", "Cancel")),
            Mode::ConfirmDelete => bar
                .child(div().text_size(px(Theme::FONT_CAPTION)).text_color(c(Theme::danger())).child(match self.selected_row() {
                    Row::Desktop(i) => match self.desktop(i) {
                        Some(d) => format!("Delete “{}”? Its apps move to a neighbouring desktop.", display_name(d)),
                        None => "Delete this desktop?".to_string(),
                    },
                    _ => String::new(),
                }))
                .child(div().flex_1())
                .child(hint("↵", "Delete"))
                .child(hint("esc", "Cancel")),
            Mode::Browse if self.tab == Tab::Ports => bar
                .child(Self::button("b-refresh", "refresh-cw", "Refresh", cx, |t, _| {
                    t.refresh_ports();
                }))
                .child(div().flex_1())
                .child(hint("/", "Search"))
                .child(hint("del", "Close"))
                .child(hint("esc", "Close window")),
            Mode::Browse => match self.selected_row() {
                Row::Desktop(_) => bar
                    .child(Self::button("b-new", "plus", "New desktop", cx, |t, _| t.act_new()))
                    .child(div().flex_1())
                    .child(hint("↵", "Set shortcut"))
                    .child(hint("esc", "Close")),
                Row::Orphan(_) => bar
                    .child(Self::button("b-clear", "delete", "Remove", cx, |t, cx| t.act_clear(cx)))
                    .child(div().flex_1())
                    .child(hint("esc", "Close")),
                Row::Autostart => bar
                    .child(div().flex_1())
                    .child(hint("↵", "Toggle"))
                    .child(hint("esc", "Close")),
                _ => bar
                    .child(div().flex_1())
                    .child(hint("↵", "Change"))
                    .child(hint("esc", "Close")),
            },
        }
        .into_any_element()
    }
}

fn section(t: &str) -> AnyElement {
    div()
        .flex_none()
        .px(px(Theme::SURFACE_PAD))
        .pt(px(16.))
        .pb(px(6.))
        .text_size(px(Theme::FONT_LABEL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(c(Theme::text_subtle()))
        .child(t.to_string())
        .into_any_element()
}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl gpui::Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows();
        let mut children: Vec<AnyElement> = vec![];
        let mut selected_child = 0;
        if self.tab != Tab::Ports {
            children.push(
                div()
                    .flex_none()
                    .px(px(Theme::SURFACE_PAD))
                    .pb(px(12.))
                    .text_size(px(Theme::FONT_CAPTION))
                    .text_color(c(Theme::text_muted()))
                    .child(self.tab.help())
                    .into_any_element(),
            );
        }
        for (i, row) in rows.iter().enumerate() {
            if matches!(row, Row::Orphan(_)) && !matches!(rows.get(i.wrapping_sub(1)), Some(Row::Orphan(_))) {
                children.push(section("Unused shortcuts"));
            }
            if i == self.selected {
                selected_child = children.len();
            }
            children.push(self.row_view(i, row, cx));
        }
        if self.tab == Tab::General {
            children.push(
                div()
                    .flex_none()
                    .px(px(Theme::SURFACE_PAD))
                    .pt(px(16.))
                    .text_size(px(Theme::FONT_CAPTION))
                    .text_color(c(Theme::text_subtle()))
                    .child("Chhondo keeps running in the tray after you close this window. Quit it from the tray icon.")
                    .into_any_element(),
            );
        }
        if self.tab == Tab::Ports && rows.is_empty() {
            children.push(
                div()
                    .flex_none()
                    .px(px(Theme::SURFACE_PAD))
                    .pt(px(24.))
                    .text_size(px(Theme::FONT_CAPTION))
                    .text_color(c(Theme::text_subtle()))
                    .child("No ports match.")
                    .into_any_element(),
            );
        }
        self.scroll.scroll_to_item(selected_child);
        let tabs = div().flex().gap(px(4.)).children(Tab::ALL.iter().enumerate().map(|(n, t)| {
            let t = *t;
            let active = t == self.tab;
            div()
                .id(("tab", n))
                .cursor_pointer()
                .h(px(32.))
                .px(px(Theme::SURFACE_PAD))
                .flex()
                .items_center()
                .rounded(px(Theme::RADIUS_ROW))
                .text_size(px(Theme::FONT_BODY))
                .font_weight(if active { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                .text_color(c(if active { Theme::text() } else { Theme::text_muted() }))
                .bg(c(if active { Theme::surface_selected() } else { Theme::bg() }))
                .hover(|s| s.bg(c(Theme::surface_selected())))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        if matches!(this.mode, Mode::Browse) {
                            this.set_tab(t);
                            cx.notify();
                        }
                    }),
                )
                .gap(px(8.))
                .child(icon(
                    match t {
                        Tab::Desktops => "monitor",
                        Tab::Shortcuts => "keyboard",
                        Tab::General => "sliders",
                        Tab::Ports => "network",
                    },
                    15.,
                    if active { Theme::text() } else { Theme::text_muted() },
                ))
                .child(t.title())
        }));
        div()
            .id("settings")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.on_key(ev, window, cx)))
            .size_full()
            .flex()
            .flex_col()
            .bg(c(Theme::bg()))
            .overflow_hidden()
            .font_family(Theme::FONT)
            .child(
                div()
                    .h(px(Theme::BAR_H))
                    .flex_none()
                    .px(px(Theme::INSET))
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(c(Theme::border()))
                    .child(tabs)

            )
            .children((self.tab == Tab::Ports).then(|| {
                div().flex_none().px(px(Theme::INSET)).pt(px(16.)).flex().items_center().gap(px(8.)).child(div().flex_1().min_w_0().child(self.search_box(cx))).child(self.state_chips(cx))
            }))
            .child(
                div()
                    .id("settings-list")
                    .flex_1()
                    .min_h_0()
                    .px(px(Theme::INSET))
                    .pt(px(if self.tab == Tab::Ports { 8. } else { 16. }))
                    .pb(px(Theme::INSET))
                    .gap(px(2.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .flex()
                    .flex_col()
                    .children(children),
            )
            .child(self.footer(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chhondo_core::{DesktopBackend, DesktopId, FakeBackend};
    use gpui::TestAppContext;
    use std::cell::RefCell;

    struct FakeHost {
        committed: RefCell<Vec<Settings>>,
        paused: RefCell<i32>,
        fail_with: RefCell<Option<String>>,
        service: Arc<Service>,
        fake: Arc<FakeBackend>,
        listeners: RefCell<Vec<Listener>>,
        closed: RefCell<Vec<u32>>,
    }
    impl FakeHost {
        fn new(tag: &str, n: usize) -> Rc<Self> {
            let dir = std::env::temp_dir().join(format!("chhondo-set-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let fake = Arc::new(FakeBackend::new(n));
            Rc::new(Self {
                committed: RefCell::default(),
                paused: RefCell::default(),
                fail_with: RefCell::default(),
                service: Arc::new(Service::new(fake.clone(), dir)),
                fake,
                listeners: RefCell::default(),
                closed: RefCell::default(),
            })
        }
        fn last(&self) -> Settings {
            self.committed.borrow().last().cloned().expect("a commit")
        }
    }
    impl Host for FakeHost {
        fn current(&self, _: &App) -> Settings {
            self.committed.borrow().last().cloned().unwrap_or_default()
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
        fn service(&self, _: &App) -> Arc<Service> {
            self.service.clone()
        }
        fn listeners(&self) -> Result<Vec<Listener>, String> {
            Ok(self.listeners.borrow().clone())
        }
        fn close_program(&self, pid: u32) -> Result<(), String> {
            self.closed.borrow_mut().push(pid);
            self.listeners.borrow_mut().retain(|p| p.pid != pid);
            Ok(())
        }
    }

    fn listener(port: u16, name: &str, pid: u32) -> Listener {
        Listener { port, pid, name: name.into(), address: "127.0.0.1".into() }
    }

    fn port_host(tag: &str) -> Rc<FakeHost> {
        let host = FakeHost::new(tag, 2);
        *host.listeners.borrow_mut() = vec![listener(135, "svchost.exe", 900), listener(3000, "node.exe", 4242), listener(5432, "postgres.exe", 777)];
        host
    }

    #[gpui::test]
    fn ports_tab_shows_common_ports_free_or_busy_and_search_filters(cx: &mut TestAppContext) {
        let host = port_host("portlist");
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("4");
        let common = chhondo_core::ports::COMMON.len();
        v.read_with(cx, |v, _| assert_eq!((v.tab, v.rows().len()), (Tab::Ports, common + 1)));
        cx.simulate_keystrokes("/");
        cx.simulate_input("node");
        v.read_with(cx, |v, _| assert_eq!(v.rows().len(), 1));
        cx.simulate_keystrokes("escape");
        v.read_with(cx, |v, _| assert_eq!((v.rows().len(), v.filter.is_empty()), (common + 1, true)));
    }

    #[gpui::test]
    fn opening_the_ports_tab_selects_the_first_row(cx: &mut TestAppContext) {
        let host = port_host("portfirst");
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("4");
        v.read_with(cx, |v, _| assert_eq!(v.selected, 0));
    }

    #[gpui::test]
    fn state_filter_keys_show_only_busy_ports(cx: &mut TestAppContext) {
        let host = port_host("portstate");
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("4 u");
        v.read_with(cx, |v, _| assert_eq!(v.rows().len(), 2, "node and postgres"));
        cx.simulate_keystrokes("u");
        v.read_with(cx, |v, _| assert!(v.rows().len() > 2, "pressing again clears it"));
    }

    #[gpui::test]
    fn closing_a_program_needs_enter_to_confirm(cx: &mut TestAppContext) {
        let host = port_host("portkill");
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("4 u delete");
        assert!(host.closed.borrow().is_empty(), "nothing happens before confirming");
        cx.simulate_keystrokes("escape");
        assert!(host.closed.borrow().is_empty());
        cx.simulate_keystrokes("delete enter");
        assert_eq!(*host.closed.borrow(), vec![4242]);
        v.read_with(cx, |v, _| assert_eq!(v.listeners.len(), 2, "list refreshes"));
    }

    #[gpui::test]
    fn system_programs_and_free_ports_cannot_be_closed(cx: &mut TestAppContext) {
        let host = port_host("portsys");
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("4 s delete"); // svchost.exe is the only System port
        v.read_with(cx, |v, _| assert!(matches!(v.mode, Mode::Browse) && v.message.is_some()));
        cx.simulate_keystrokes("enter s f delete");
        v.read_with(cx, |v, _| assert!(matches!(v.mode, Mode::Browse)));
        assert!(host.closed.borrow().is_empty());
    }

    #[gpui::test]
    fn enter_on_a_port_does_not_toggle_start_on_login(cx: &mut TestAppContext) {
        let host = FakeHost::new("portenter", 2);
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("4 enter");
        assert!(host.committed.borrow().is_empty());
    }

    fn id(i: usize) -> DesktopId {
        DesktopId(format!("fake-{i}"))
    }

    #[gpui::test]
    fn setting_a_key_for_a_desktop_saves_it_by_desktop_id(cx: &mut TestAppContext) {
        let host = FakeHost::new("setkey", 3);
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("down enter");
        assert_eq!(*host.paused.borrow(), 1, "global shortcuts paused while recording");
        cx.simulate_keystrokes("ctrl-alt-m");
        assert_eq!(*host.paused.borrow(), 0);
        assert_eq!(host.last().desktop_keys.get(&id(1).0).map(String::as_str), Some("Ctrl+Alt+M"));
    }

    #[gpui::test]
    fn backspace_clears_a_desktops_key(cx: &mut TestAppContext) {
        let host = FakeHost::new("clear", 2);
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("enter ctrl-alt-m backspace");
        assert!(host.last().desktop_keys.is_empty());
    }

    #[gpui::test]
    fn plain_key_is_rejected_while_recording(cx: &mut TestAppContext) {
        let host = FakeHost::new("plain", 2);
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("enter a");
        assert!(host.committed.borrow().is_empty());
        v.read_with(cx, |v, _| assert!(matches!(v.mode, Mode::Recording) && v.message.is_some()));
    }

    #[gpui::test]
    fn conflict_shows_the_reason_and_keeps_the_old_key(cx: &mut TestAppContext) {
        let host = FakeHost::new("conflict", 2);
        *host.fail_with.borrow_mut() = Some("Search desktops and Go to Desktop 1 use the same shortcut".into());
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("enter alt-space");
        v.read_with(cx, |v, _| {
            assert!(v.settings.desktop_keys.is_empty());
            assert!(v.message.as_deref().unwrap().contains("same shortcut"));
        });
    }

    #[gpui::test]
    fn escape_cancels_recording_without_changes(cx: &mut TestAppContext) {
        let host = FakeHost::new("esc", 2);
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("enter escape");
        assert_eq!(*host.paused.borrow(), 0);
        assert!(host.committed.borrow().is_empty());
    }

    #[gpui::test]
    fn rename_a_desktop_from_settings(cx: &mut TestAppContext) {
        let host = FakeHost::new("rename", 2);
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("r");
        cx.simulate_input("Mail");
        cx.simulate_keystrokes("enter");
        assert_eq!(host.service.snapshot().unwrap().desktops[0].name, "Mail");
    }

    #[gpui::test]
    fn shift_arrows_rearrange_desktops_and_keys_follow_them(cx: &mut TestAppContext) {
        let host = FakeHost::new("move", 3);
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("enter ctrl-alt-m");
        cx.simulate_keystrokes("shift-down shift-down");
        let ds = host.fake.list_desktops().unwrap();
        assert_eq!(ds[2].id, id(0), "first desktop is now last");
        v.read_with(cx, |v, _| assert_eq!(v.selected, 2, "selection follows it"));
        assert_eq!(host.last().desktop_keys.get(&id(0).0).map(String::as_str), Some("Ctrl+Alt+M"));
        cx.simulate_keystrokes("shift-down"); // already last: nothing happens
        assert_eq!(host.fake.list_desktops().unwrap()[2].id, id(0));
    }

    #[gpui::test]
    fn dropping_a_row_on_another_moves_that_desktop(cx: &mut TestAppContext) {
        let host = FakeHost::new("drag", 3);
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        v.update(cx, |v, _| v.move_desktop(2, 0)); // what dropping row 3 on row 1 does
        let ids: Vec<_> = host.fake.list_desktops().unwrap().into_iter().map(|d| d.id).collect();
        assert_eq!(ids, vec![id(2), id(0), id(1)]);
        v.read_with(cx, |v, _| assert_eq!(v.selected, 0));
        v.update(cx, |v, _| v.move_desktop(1, 1)); // dropping on itself does nothing
        assert_eq!(host.fake.list_desktops().unwrap()[1].id, id(0));
    }

    #[gpui::test]
    fn dragging_a_row_with_the_mouse_rearranges(cx: &mut TestAppContext) {
        use gpui::{Modifiers, MouseButton};
        let host = FakeHost::new("mousedrag", 3);
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.run_until_parked();
        let from = cx.debug_bounds("row-0").expect("row 0 rendered").center();
        let to = cx.debug_bounds("row-2").expect("row 2 rendered").center();
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(from + gpui::point(gpui::px(0.), gpui::px(10.)), MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        let ids: Vec<_> = host.fake.list_desktops().unwrap().into_iter().map(|d| d.id).collect();
        assert_eq!(ids, vec![id(1), id(2), id(0)]);
    }

    #[gpui::test]
    fn n_creates_a_desktop_without_switching_to_it(cx: &mut TestAppContext) {
        let host = FakeHost::new("new", 2);
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("n");
        let ds = host.fake.list_desktops().unwrap();
        assert_eq!(ds.len(), 3);
        assert!(ds[0].is_current);
    }

    #[gpui::test]
    fn delete_needs_confirmation_and_drops_the_desktops_key(cx: &mut TestAppContext) {
        let host = FakeHost::new("del", 3);
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("down enter ctrl-alt-m");
        cx.simulate_keystrokes("delete escape");
        assert_eq!(host.fake.list_desktops().unwrap().len(), 3, "escape cancels");
        cx.simulate_keystrokes("delete enter");
        assert_eq!(host.fake.list_desktops().unwrap().len(), 2);
        assert!(host.last().desktop_keys.is_empty(), "its key is dropped with it");
    }

    #[gpui::test]
    fn deleting_the_last_desktop_is_refused(cx: &mut TestAppContext) {
        let host = FakeHost::new("last", 1);
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("delete");
        assert_eq!(host.fake.list_desktops().unwrap().len(), 1);
        v.read_with(cx, |v, _| assert_eq!(v.message.as_deref(), Some("Can't delete your only desktop")));
    }

    #[gpui::test]
    fn a_leftover_key_for_a_missing_desktop_can_be_removed(cx: &mut TestAppContext) {
        let host = FakeHost::new("orphan", 2);
        let mut s = Settings::default();
        s.desktop_keys.insert("gone".into(), "Ctrl+Alt+Q".into());
        host.committed.borrow_mut().push(s);
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("down down backspace"); // the orphan row follows the 2 desktops
        assert!(host.last().desktop_keys.is_empty());
    }

    #[gpui::test]
    fn autostart_toggles_with_enter_on_its_row(cx: &mut TestAppContext) {
        let host = FakeHost::new("auto", 2);
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("3 enter");
        assert!(host.last().autostart);
    }

    #[gpui::test]
    fn theme_cycles_system_light_dark_with_enter_on_its_row(cx: &mut TestAppContext) {
        let host = FakeHost::new("theme", 2);
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("3 down enter");
        assert_eq!(host.last().theme, ThemeMode::Light);
        cx.simulate_keystrokes("enter");
        assert_eq!(host.last().theme, ThemeMode::Dark);
        cx.simulate_keystrokes("enter");
        assert_eq!(host.last().theme, ThemeMode::System);
    }

    #[gpui::test]
    fn tabs_switch_with_tab_and_arrows_and_show_their_own_rows(cx: &mut TestAppContext) {
        let host = FakeHost::new("tabs", 2);
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        v.read_with(cx, |v, _| assert_eq!((v.tab, v.rows().len()), (Tab::Desktops, 2)));
        cx.simulate_keystrokes("tab");
        v.read_with(cx, |v, _| assert_eq!((v.tab, v.rows().len()), (Tab::Shortcuts, 4)));
        cx.simulate_keystrokes("right left left");
        v.read_with(cx, |v, _| assert_eq!(v.tab, Tab::Desktops));
        cx.simulate_keystrokes("left");
        v.read_with(cx, |v, _| assert_eq!(v.tab, Tab::Ports, "wraps around"));
    }

    #[gpui::test]
    fn a_global_shortcut_is_changed_from_the_shortcuts_tab(cx: &mut TestAppContext) {
        let host = FakeHost::new("shortcuts", 2);
        let h = host.clone();
        let (_v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("2 enter ctrl-alt-p");
        assert_eq!(host.last().palette_hotkey, "Ctrl+Alt+P");
    }

    #[gpui::test]
    fn selection_stays_valid_when_a_desktop_disappears_behind_our_back(cx: &mut TestAppContext) {
        let host = FakeHost::new("ext", 3);
        let h = host.clone();
        let (v, cx) = cx.add_window_view(move |w, cx| SettingsView::new(h, w, cx));
        cx.simulate_keystrokes("down down");
        host.fake.remove(&id(2)).unwrap();
        v.update(cx, |v, _| v.reload());
        v.read_with(cx, |v, _| assert!(v.selected < v.rows().len()));
        cx.simulate_keystrokes("enter escape"); // must not panic
    }
}
