<p align="center"><img src="assets/logo/chhondo.png" width="96" alt="Chhondo logo"></p>

# Chhondo

Give each Windows desktop its own keyboard shortcut, and create, rename, rearrange or delete desktops from one small window.

![Chhondo](docs/screenshots/settings.png)

## Use it

1. Run `chhondo.exe`. It stays in the tray after you close the window.
2. Select a desktop, press **Enter**, then press the keys you want (for example **Ctrl+Alt+W**).
3. Press those keys anywhere to jump to that desktop.

Drag rows to rearrange. Press **Alt+Space** to search desktops by name. Turn on **Start on login** in General to have your shortcuts after every restart.

## Build

```
cargo build --release
```

Needs Windows 11, Rust and the Visual Studio C++ build tools.
