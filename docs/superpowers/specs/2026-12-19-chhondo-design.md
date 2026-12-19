# Chhondo — design

Date: 2026-12-19 · Status: draft, awaiting approval

## Intent
Chhondo is a lightweight, keyboard-first manager for the operating system's **real** virtual desktops (Windows Virtual Desktops, macOS Spaces). It exists to make switching, organising and moving between desktops fast, with a Raycast-like interface. The app never simulates desktops; it only drives the OS. (The user has not said *why* they want it beyond this; revisit if priorities conflict.)

## Goals
- Global shortcuts to switch desktops (next/prev/jump to N).
- Create, delete, rename desktops; names persist.
- Move a window to another desktop.
- Overview: all desktops and their running apps/windows.
- Floating command palette (global hotkey) for all actions.
- System tray / menu bar icon, start on login, custom shortcuts, persisted preferences.
- Fast to open (<100 ms to visible), low idle memory, no background polling loops beyond OS events.

## Non-goals / anti-goals
- No in-app fake desktops, no window tiling, no light theme in v1.
- Must not feign unsupported abilities: if an OS cannot do an action, the UI hides or disables it with a reason.
- Must not crash or corrupt desktops when private OS APIs change; fail closed with a clear message.

## Constraints
- Rust + GPUI for all UI. TOML for settings.
- Windows and macOS only. Platform code isolated behind one trait.
- Developed on Windows 11 build 26300. **macOS code cannot be built or tested here.**
- Rust toolchain installed by me for this work; it is removed when work is finished (MSVC Build Tools were pre-existing and stay).

## Approaches considered
1. **Windows-first, then macOS — chosen.** Full verification on Windows; macOS written from research behind capability flags, unverified until built on a Mac.
2. Both platforms at equal depth: rejected, half the code untestable here.
3. Own COM bindings instead of `winvd`: fallback only if `winvd` fails on build 26300.

## Architecture
Cargo workspace:
- `chhondo-core` — domain types (`Desktop`, `WindowInfo`, `DesktopId`), app state, command registry, settings/names persistence, fuzzy matching. No OS or UI code.
- `chhondo-platform` — `trait DesktopBackend { capabilities(), list_desktops(), current(), switch(id), create(), remove(id), move_window(win, id), windows(), subscribe(events) }`. Modules `windows/` and `macos/` selected with `cfg(target_os)`. Also hotkeys, tray, autostart behind small traits.
- `chhondo-app` — GPUI app: palette window, overview window, settings view, tray wiring.

`Capabilities` flags (`can_create`, `can_remove`, `can_move_window`, `can_rename_native`, ...) drive the UI.

## Platform plan
**Windows**
- Desktop operations via `winvd` (private `IVirtualDesktopManagerInternal`), supports 24H2+. Public `IVirtualDesktopManager` for "is window on current desktop"/move-by-GUID where sufficient. Window enumeration via `EnumWindows` filtered to real top-level app windows (visible, not cloaked, not tool windows). Desktop change events via winvd listener, not polling.
- Names: Windows supports names natively through the private API; also stored in Chhondo's file as the source of truth for display.
- Hotkeys: `RegisterHotKey` (via `global-hotkey`). Tray: `tray-icon`. Autostart: `HKCU\...\Run`.

**macOS** (unverified, best-effort)
- Private SkyLight/CGS functions for listing Spaces and switching; window listing via `CGWindowListCopyWindowInfo`; permissions: Accessibility + Screen Recording prompts handled in onboarding.
- Create/delete and move-window-between-Spaces are expected to need SIP changes or Dock injection. Capability flags default to **off** for these unless a probe at startup shows they work.
- Names: macOS has none; Chhondo stores names keyed by Space UUID.
- Hotkeys via `global-hotkey`, menu bar via `tray-icon`, autostart via a LaunchAgent plist.

## UI and design language
Raycast-inspired, dark only. The installed `jakubkrehel/skills` guidelines (`better-colors`, `better-typography`, `better-motion`, `better-layout`, `better-ui`, `better-accessibility`) are applied as principles, translated from web to GPUI: semantic color tokens with measured contrast, concentric radii, tabular numerals for counts, short ease-out transitions (~120–180 ms, nothing that scales from zero), reduced-motion respected, full keyboard operation with visible focus.
Surfaces:
- **Palette** (centered, frameless, ~680×~420): search field, grouped results (Desktops, Windows, Actions), shortcut hints right-aligned, `↑↓` navigate, `⏎` run, `⌘/Ctrl+K` secondary actions, `Esc` dismiss. Hides on focus loss.
- **Overview**: grid of desktop cards with app icon rows and window counts; arrow-key navigation; `⏎` switch, `R` rename, `M` move window, `⌫` delete (confirm).
- **Settings**: shortcuts (record-a-key), autostart, appearance basics.
- Copy is short, imperative, no jargon (`better-writing`).

## Persistence
`%APPDATA%\Chhondo\settings.toml` (macOS: `~/Library/Application Support/Chhondo/`): shortcuts, autostart flag, palette hotkey. `names.toml`: desktop ID → name. Atomic writes; unknown keys preserved; invalid files fall back to defaults and are backed up.

## Testing and verification
- Unit tests in `chhondo-core` (fuzzy match, settings round-trip, name mapping, command registry) with a `FakeBackend` implementing the trait.
- Windows integration checks run manually against real desktops (create, switch, rename, move, delete) and recorded in the final report.
- macOS: compiles only behind `cfg`; I will state plainly that it is unverified.

## Delivery order
1. Workspace, core, settings, fake backend + tests.
2. Windows backend; verify on this machine (first risk: `winvd` on build 26300).
3. Palette UI → overview → tray/hotkeys/autostart → settings.
4. macOS backend and packaging notes.
5. Remove the Rust toolchain I installed (see memory note), delete `target/`.

## Left to the builder
Exact GPUI/gpui-component version pins (to be chosen after confirming what compiles on Windows), exact color values, hotkey defaults, icon design.

## Known risks
- GPUI is pre-1.0; API churn and Windows rough edges (transparency, focus handling for a floating palette).
- `winvd` may not match build 26300's private interfaces; fallback is own bindings (approach 3), which adds time.
- macOS behaviour can't be validated here.
- Window icons/thumbnails in overview may be limited to app icons in v1.
