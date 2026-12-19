<p align="center"><img src="assets/logo/chhondo.png" width="96" alt="Chhondo logo"></p>

# Chhondo

Chhondo gives each Windows desktop its own keyboard shortcut. It also lets you create, rename, rearrange and delete desktops from one small window.

![The Chhondo window, listing four desktops with their shortcuts](docs/screenshots/settings.png)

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

## Close a program

Open the **Processes** tab to see every program running on your PC, how much memory each uses, and the port it listens on, if any.

![The Processes tab, listing programs with their memory use](docs/screenshots/processes.png)

1. Select the program. Press **/** to search by name, PID or port.
2. Press **Delete**.
3. Press **Enter** to confirm.

The program closes right away, so unsaved work in it is lost. Windows' own programs can't be closed from here.

## Keep it running

Closing the window doesn't quit Chhondo. It keeps running in the tray, so your shortcuts keep working. To have them after every restart, turn on **Start on login** in the General tab.

## Other things you can do

- **Rearrange desktops:** drag a row, or press **Shift+↑** or **Shift+↓**.
- **Search desktops:** press **Alt+Space** and type part of a name.
- **Reopen the window:** double-click `chhondo.exe` again, or press **Ctrl+Alt+O**.

## Build it yourself

Install [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then run:

```
cargo build --release
```

The app is `target/release/chhondo-app.exe`.
