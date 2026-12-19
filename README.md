<p align="center">
  <img src="assets/logo/chhondo.png" width="96" alt="Chhondo logo">
</p>

<h1 align="center">Chhondo</h1>

<p align="center">Give every desktop its own shortcut, and keep them organised.</p>

---

## What it is

Windows lets you have several virtual desktops: one for work, one for study, one for games. Switching between them is slow, though. You either cycle through them one at a time or open Task View and click.

Chhondo fixes that. You give each desktop a name and its own keyboard shortcut, such as **Ctrl+Alt+W** for Work or **Ctrl+Alt+G** for Gaming. Press the shortcut from anywhere and you're there.

It also lets you create, rename, delete and rearrange your desktops from one small window. Everything it does uses Windows' own desktops, so they also show up in Task View.

![The Desktops page](docs/screenshots/settings.png)

## Getting started

1. Download `chhondo.exe` (or build it yourself, see below).
2. Double-click it. The Chhondo window opens, and its icon appears in the system tray.
3. Closing the window does not quit Chhondo. It keeps running in the tray, so your shortcuts keep working.

To open the window again, double-click `chhondo.exe` again, choose **Settings** from the tray icon's menu, or press **Ctrl+Alt+O**.

## Give a desktop its own shortcut

1. Open the **Desktops** page.
2. Select a desktop with the arrow keys or by clicking it.
3. Press **Enter**.
4. Press the keys you want, for example **Ctrl+Alt+W**. Include at least one of Ctrl, Alt or Shift.

That's it. The shortcut is saved straight away and works from any app.

To remove a shortcut, select the desktop and press **Backspace**. The desktop then falls back to its default key.

Your first nine desktops already have default shortcuts, **Ctrl+Alt+1** to **Ctrl+Alt+9**, by position. These are marked *Default* in the list. A shortcut you set yourself stays with that desktop, even when you move it.

If two things use the same keys, Chhondo tells you which ones clash and keeps your old shortcut.

## Manage your desktops

| To do this | Do this |
| --- | --- |
| Create a desktop | Click **New desktop**, or press **N** |
| Rename a desktop | Select it and press **R**, or click the pencil |
| Rearrange desktops | Drag a row by its handle, or press **Shift+↑** / **Shift+↓** |
| Delete a desktop | Select it and press **Delete**, then **Enter** to confirm |

Deleting a desktop moves the apps that were open on it to the desktop next to it. You can't delete your only desktop.

## Search your desktops

Press **Alt+Space** anywhere to open a search box. Type part of a desktop's name and press **Enter** to go there. The same box also has next desktop, previous desktop and Settings.

![The search box](docs/screenshots/palette.png)

## Other shortcuts

The **Shortcuts** page lists the shortcuts that work everywhere. Select one and press **Enter** to change it.

| Shortcut | What it does |
| --- | --- |
| **Alt+Space** | Search desktops |
| **Ctrl+Alt+O** | Open the Chhondo window |
| **Ctrl+Alt+→** | Next desktop |
| **Ctrl+Alt+←** | Previous desktop |

![The Shortcuts page](docs/screenshots/shortcuts.png)

## Start with Windows

Open the **General** page and turn on **Start on login**. Chhondo then starts quietly in the tray each time you sign in, so your shortcuts are always ready.

![The General page](docs/screenshots/general.png)

## Keyboard reference

| Key | In the Chhondo window |
| --- | --- |
| **Tab**, **←** / **→**, or **1**, **2**, **3** | Switch page |
| **↑** / **↓** | Move the selection |
| **Enter** | Set a shortcut, or turn a setting on or off |
| **Backspace** | Remove a desktop's shortcut |
| **Esc** | Cancel, or close the window |

## Where your settings live

Desktop names and shortcuts are saved in `%APPDATA%\Chhondo` as plain text files (`settings.toml` and `names.toml`). If something goes wrong, `chhondo.log` in the same folder says what happened.

## Requirements

- Windows 11. Chhondo uses Windows' own virtual desktops through the same interfaces Task View uses.
- macOS support is written but has not been tested on a Mac yet. On macOS, Apple doesn't let other apps create, delete or rearrange desktops, so only switching would work there.

## Build it yourself

You need [Rust](https://rustup.rs) and, on Windows, the Visual Studio C++ build tools.

```
cargo build --release
```

The app is at `target/release/chhondo-app.exe`. Run the tests with `cargo test --workspace`.

To try the interface without touching your real desktops, set `CHHONDO_DEMO=1` before starting it. Chhondo then shows four pretend desktops. This is how the screenshots above were made.

## How it's built

Chhondo is written in Rust with the [GPUI](https://www.gpui.rs) interface library. The code is split into three parts:

- `crates/chhondo-core`: settings, shortcuts and desktop logic, with no operating-system code.
- `crates/chhondo-platform`: the Windows and macOS code (desktops, global shortcuts, tray, start on login).
- `crates/chhondo-app`: the windows you see.

Windows desktop control comes from the [winvd](https://github.com/Ciantic/VirtualDesktopAccessor) crate, with one small addition for rearranging desktops (in `vendor/winvd`). Icons are from [Lucide](https://lucide.dev) and the font is [Inter](https://rsms.me/inter/).
