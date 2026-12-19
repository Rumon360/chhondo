# Dependency notes
- `gpui = 0.3.0` + `gpui_platform = 0.3.0` (crates.io). Builds and opens a window on Windows 11 build 26300.
- `gpui-component 1.0.0` is NOT used: it depends on `gpui-pre`, a different package from `gpui`, so mixing them risks two GPUI copies. Widgets (input, list, cards) are built in-house.
