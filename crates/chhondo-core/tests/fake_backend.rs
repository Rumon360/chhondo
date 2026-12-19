use chhondo_core::{BackendError, DesktopBackend, DesktopId, FakeBackend, WindowId};

#[test]
fn fake_remove_last_desktop_returns_last_desktop_error() {
    let b = FakeBackend::new(1);
    let id = b.list_desktops().unwrap()[0].id.clone();
    assert_eq!(b.remove(&id), Err(BackendError::LastDesktop));
    assert_eq!(b.list_desktops().unwrap().len(), 1);
}

#[test]
fn fake_switch_unknown_id_returns_not_found() {
    let b = FakeBackend::new(2);
    assert_eq!(b.switch(&DesktopId("nope".into())), Err(BackendError::NotFound));
}

#[test]
fn fake_create_then_list_has_n_plus_one() {
    let b = FakeBackend::new(3);
    let id = b.create().unwrap();
    let list = b.list_desktops().unwrap();
    assert_eq!(list.len(), 4);
    assert!(list.iter().any(|d| d.id == id));
}

#[test]
fn fake_move_window_updates_window_desktop() {
    let b = FakeBackend::new(2);
    let ds = b.list_desktops().unwrap();
    b.add_window(WindowId(7), "Notes", "notepad", &ds[0].id);
    b.move_window(WindowId(7), &ds[1].id).unwrap();
    let w = b.list_windows().unwrap();
    assert_eq!(w[0].desktop, ds[1].id);
}

#[test]
fn fake_remove_moves_windows_to_neighbour_and_fixes_current() {
    let b = FakeBackend::new(2);
    let ds = b.list_desktops().unwrap();
    b.add_window(WindowId(1), "A", "a", &ds[1].id);
    b.switch(&ds[1].id).unwrap();
    b.remove(&ds[1].id).unwrap();
    let list = b.list_desktops().unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0].is_current);
    assert_eq!(b.list_windows().unwrap()[0].desktop, list[0].id);
}
