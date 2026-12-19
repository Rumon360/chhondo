# macOS notes (unverified)

The macOS backend was written from public research and **type-checked by cross-compiling
(`cargo check -p chhondo-platform --target aarch64-apple-darwin`). It has never been run on a Mac.**

## What works / what doesn't
| Feature | macOS | How |
|---|---|---|
| List desktops, current desktop | expected | private SkyLight `CGSCopyManagedDisplaySpaces` (read-only), loaded with `dlopen`; falls back to "unsupported" if missing |
| Switch to desktop 1–9 | expected | posts the system shortcut **Ctrl+N** with `CGEvent` |
| Windows per desktop | expected | `CGWindowListCopyWindowInfo` + SkyLight `CGSCopySpacesForWindows` |
| Create / delete desktop | **not available** | needs SIP disabled or Dock injection (yabai-style); UI hides these |
| Move window to another desktop | **not available** | same |
| Rename | Chhondo-side only | macOS has no desktop names; stored by Space UUID in `names.toml` |
| Live change events | **not available** | views re-read when opened |

## Permissions to grant
- **Accessibility** (System Settings → Privacy & Security): lets Chhondo post Ctrl+N.
- **Screen Recording**: without it, window titles are empty and the app name is shown instead.
- Enable **Keyboard → Keyboard Shortcuts → Mission Control → Switch to Desktop N**, otherwise switching does nothing.

## First things to test on a Mac
1. `cargo run -p chhondo-app` starts and the palette opens with Alt+Space (may clash with Spotlight/Raycast: change it in Settings).
2. Desktops list matches Mission Control; the current one is marked.
3. Selecting a desktop switches to it.
4. Windows listed under the right desktop.
5. `GPUI` itself needs full Xcode (Metal) to build on macOS.
