use crate::model::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    SwitchTo(DesktopId),
    Next,
    Prev,
    Create,
    Remove(DesktopId),
    Rename(DesktopId),
    MoveWindowTo(WindowId, DesktopId),
    OpenOverview,
    OpenSettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Desktops,
    Windows,
    Actions,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteItem {
    pub group: Group,
    pub title: String,
    pub subtitle: String,
    pub command: Command,
}

/// Display name: user name, else "Desktop N".
pub fn display_name(d: &Desktop) -> String {
    if d.name.trim().is_empty() { format!("Desktop {}", d.index + 1) } else { d.name.clone() }
}

/// Items the palette can offer right now. Actions the OS can't do are omitted, not disabled.
pub fn build_items(desktops: &[Desktop], windows: &[WindowInfo], caps: &Capabilities) -> Vec<PaletteItem> {
    let mut items = vec![];
    for d in desktops {
        items.push(PaletteItem {
            group: Group::Desktops,
            title: display_name(d),
            subtitle: if d.is_current { "Current desktop".into() } else { "Switch to desktop".into() },
            command: Command::SwitchTo(d.id.clone()),
        });
    }
    for w in windows {
        let on = desktops.iter().find(|d| d.id == w.desktop).map(display_name).unwrap_or_default();
        items.push(PaletteItem {
            group: Group::Windows,
            title: if w.title.trim().is_empty() { w.app_name.clone() } else { w.title.clone() },
            subtitle: format!("{} · {}", w.app_name, on),
            command: Command::SwitchTo(w.desktop.clone()),
        });
    }
    let act = |title: &str, sub: &str, command| PaletteItem {
        group: Group::Actions,
        title: title.into(),
        subtitle: sub.into(),
        command,
    };
    items.push(act("Next desktop", "Switch right", Command::Next));
    items.push(act("Previous desktop", "Switch left", Command::Prev));
    items.push(act("Show overview", "All desktops and apps", Command::OpenOverview));
    items.push(act("Settings", "Desktop keys, shortcuts, start on login", Command::OpenSettings));
    if caps.can_create {
        items.push(act("New desktop", "Create and switch", Command::Create));
    }
    if let Some(cur) = desktops.iter().find(|d| d.is_current) {
        items.push(act("Rename current desktop", "Give it a name", Command::Rename(cur.id.clone())));
        if caps.can_remove && desktops.len() > 1 {
            items.push(act("Delete current desktop", "Windows move to a neighbour", Command::Remove(cur.id.clone())));
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(i: usize, cur: bool) -> Desktop {
        Desktop { id: DesktopId(format!("d{i}")), index: i, name: String::new(), is_current: cur }
    }
    const ALL: Capabilities = Capabilities { can_create: true, can_remove: true, can_move_window: true, can_rename_native: false };

    #[test]
    fn items_omit_create_when_capability_false() {
        let caps = Capabilities { can_create: false, ..ALL };
        let items = build_items(&[d(0, true), d(1, false)], &[], &caps);
        assert!(!items.iter().any(|i| i.command == Command::Create));
        assert!(build_items(&[d(0, true)], &[], &ALL).iter().any(|i| i.command == Command::Create));
    }

    #[test]
    fn delete_hidden_when_only_one_desktop() {
        let items = build_items(&[d(0, true)], &[], &ALL);
        assert!(!items.iter().any(|i| matches!(i.command, Command::Remove(_))));
    }

    #[test]
    fn unnamed_desktop_displays_number() {
        assert_eq!(display_name(&d(2, false)), "Desktop 3");
    }

    #[test]
    fn window_with_empty_title_uses_app_name() {
        let w = WindowInfo { id: WindowId(1), title: "".into(), app_name: "Notepad".into(), desktop: DesktopId("d0".into()) };
        let items = build_items(&[d(0, true)], &[w], &ALL);
        assert!(items.iter().any(|i| i.group == Group::Windows && i.title == "Notepad"));
    }
}

#[cfg(test)]
mod settings_item_tests {
    use super::*;

    #[test]
    fn settings_is_always_offered() {
        let caps = Capabilities { can_create: false, can_remove: false, can_move_window: false, can_rename_native: false };
        assert!(build_items(&[], &[], &caps).iter().any(|i| i.command == Command::OpenSettings));
    }
}
