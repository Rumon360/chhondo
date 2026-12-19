//! Run manually on a real Windows 11 desktop: `cargo test -p chhondo-platform -- --ignored --nocapture`
#![cfg(windows)]
use chhondo_platform::default_backend;

#[test]
#[ignore]
fn live_probe_lists_desktops_and_windows() {
    let b = default_backend().expect("backend should initialise on this Windows build");
    let ds = b.list_desktops().unwrap();
    println!("desktops: {ds:#?}");
    assert!(!ds.is_empty());
    assert_eq!(ds.iter().filter(|d| d.is_current).count(), 1);
    let ws = b.list_windows().unwrap();
    println!("{} windows, first 5: {:#?}", ws.len(), &ws[..ws.len().min(5)]);
}

#[test]
#[ignore]
fn live_create_switch_rename_remove_roundtrip() {
    let b = default_backend().unwrap();
    let start = b.list_desktops().unwrap();
    let home = start.iter().find(|d| d.is_current).unwrap().id.clone();
    let new = b.create().unwrap();
    assert_eq!(b.list_desktops().unwrap().len(), start.len() + 1);
    b.rename(&new, "Chhondo test").unwrap();
    assert_eq!(b.list_desktops().unwrap().iter().find(|d| d.id == new).unwrap().name, "Chhondo test");
    b.switch(&new).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert!(b.list_desktops().unwrap().iter().find(|d| d.id == new).unwrap().is_current);
    b.switch(&home).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(400));
    b.remove(&new).unwrap();
    assert_eq!(b.list_desktops().unwrap().len(), start.len());
}

#[test]
#[ignore]
fn live_rearrange_desktops() {
    let b = default_backend().unwrap();
    let start = b.list_desktops().unwrap().len();
    assert!(b.can_reorder());
    let a = b.create().unwrap();
    let c = b.create().unwrap(); // order: ..., a, c
    b.move_desktop(&c, start).unwrap(); // c before a
    let ids: Vec<_> = b.list_desktops().unwrap().into_iter().map(|d| d.id).collect();
    assert_eq!(ids[start], c);
    assert_eq!(ids[start + 1], a);
    b.remove(&a).unwrap();
    b.remove(&c).unwrap();
    assert_eq!(b.list_desktops().unwrap().len(), start);
}
