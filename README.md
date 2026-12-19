<p align="center"><img src="assets/logo/chhondo.png" width="96" alt="Chhondo logo"></p>

# Chhondo

Chhondo gives each Windows desktop its own keyboard shortcut. It also shows which programs are using your ports, so you can close them.

*Chhondo* (ছন্দ) is Bengali for rhythm. The logo is its first letter, ছ.

## Screenshots

<table>
  <tr>
    <td><img src="docs/screenshots/settings.png" alt="Desktops tab: four desktops, each with a shortcut"></td>
    <td><img src="docs/screenshots/ports.png" alt="Ports tab: busy and free ports, with the program on each"></td>
  </tr>
  <tr>
    <td align="center">Desktops</td>
    <td align="center">Ports</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/shortcuts.png" alt="Shortcuts tab: the keys for search, settings and switching"></td>
    <td><img src="docs/screenshots/palette.png" alt="Search: type part of a desktop name to jump to it"></td>
  </tr>
  <tr>
    <td align="center">Shortcuts</td>
    <td align="center">Search</td>
  </tr>
</table>

## Download

1. Go to [Releases](https://github.com/Rumon360/chhondo/releases/latest).
2. Download `chhondo.exe`.
3. Double-click it.

It needs Windows 11 and has nothing to install. Windows may say the publisher is unknown, because the file isn't signed. Select **More info**, then **Run anyway**.

## Use it

**Set a shortcut for a desktop.** Select the desktop, press **Enter**, then press the keys you want. Press **Backspace** to remove it.

**Manage desktops.** Press **N** for a new one, **R** to rename, **Delete** to delete. To rearrange, drag a row or press **Shift+↑** or **Shift+↓**.

**Close a program using a port.** Open the **Ports** tab. Select a port, press **Delete**, then **Enter**. The program closes at once, so unsaved work is lost. Windows' own programs are locked.

**Find things fast.** Press **/** on the Ports tab to search. Press **Alt+Space** anywhere to search desktops.

Closing the window doesn't quit Chhondo. It keeps running in the tray so your shortcuts work. Turn on **Start on login** in the General tab to have them after a restart. To reopen the window, press **Ctrl+Alt+O**.

## Built with

[Rust](https://www.rust-lang.org) and [GPUI](https://www.gpui.rs) for the app, [winvd](https://github.com/ciantic/VirtualDesktopAccessor) for Windows desktops, [listeners](https://crates.io/crates/listeners) for ports, [Inter](https://rsms.me/inter/) for text and [Lucide](https://lucide.dev) for icons. GitHub Actions builds each release.

## Build it yourself

Install [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then run:

```
cargo build --release
```

The app is `target/release/chhondo-app.exe`.
