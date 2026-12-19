<p align="center"><img src="assets/logo/chhondo.png" width="96" alt="Chhondo logo"></p>

# Chhondo

Chhondo gives each Windows desktop its own keyboard shortcut. It also lets you create, rename, rearrange and delete desktops from one small window.

![The Chhondo window, listing four desktops with their shortcuts](docs/screenshots/settings.png)

## What the name means

*Chhondo* (ছন্দ) is a Bengali word for rhythm or meter, the pattern that gives a poem its beat. The logo uses its first letter, ছ.

## Download

1. Go to [Releases](https://github.com/Rumon360/chhondo/releases/latest).
2. Download `chhondo.exe`.
3. Double-click it.

Chhondo needs Windows 11. It is one file, so there is nothing to install.

Windows may warn that the app is from an unknown publisher, because the file isn't code-signed. Select **More info**, then **Run anyway**.

## Set a shortcut for a desktop

1. Select a desktop.
2. Press **Enter**.
3. Press the keys you want, such as **Ctrl+Alt+W**.

Press those keys from any app to jump to that desktop. To remove a shortcut, select the desktop and press **Backspace**.

## See what's using a port

Open the **Ports** tab to check whether a dev server is running. It lists the busy ports first, with the program and PID on each, then the common ones that are free: React, Next.js, Vite, Django, Go, PostgreSQL, MongoDB and more.

![The Ports tab, listing busy and free ports with the program on each](docs/screenshots/ports.png)

1. Select a port. Press **/** to search by port or program. Press **F**, **U** or **S** to show only Free, In use or System ports.
2. Press **Delete** to close the program using it.
3. Press **Enter** to confirm.

The program closes right away, so unsaved work in it is lost. Windows' own programs can't be closed from here.

## Keep it running

Closing the window doesn't quit Chhondo. It keeps running in the tray, so your shortcuts keep working. To have them after every restart, turn on **Start on login** in the General tab.

## Other things you can do

- **Rearrange desktops:** drag a row, or press **Shift+↑** or **Shift+↓**.
- **Search desktops:** press **Alt+Space** and type part of a name.
- **Reopen the window:** double-click `chhondo.exe` again, or press **Ctrl+Alt+O**.

## Built with

- **[Rust](https://www.rust-lang.org)**, for a small, fast, single-file app.
- **[GPUI](https://www.gpui.rs)**, the interface toolkit from the Zed editor. It draws the window on the GPU.
- **[winvd](https://github.com/ciantic/VirtualDesktopAccessor)**, which talks to Windows virtual desktops. I added a function to it so desktops can be rearranged.
- **[windows](https://github.com/microsoft/windows-rs)**, **global-hotkey** and **tray-icon**, for shortcuts that work everywhere and the tray icon.
- **[listeners](https://crates.io/crates/listeners)**, to find the programs using each port.
- **[Inter](https://rsms.me/inter/)** for text and **[Lucide](https://lucide.dev)** for icons.
- **GitHub Actions**, which tests and builds each release.

## Build it yourself

Install [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then run:

```
cargo build --release
```

The app is `target/release/chhondo-app.exe`.
