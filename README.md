<p align="center">
  <img src="port/AppIcon.png" alt="RSCode" width="128" height="128">
</p>

<h1 align="center">RSCode for Linux</h1>

<p align="center">Latest version <strong>v1.151.0.5.2-privacy</strong></p>

RSCode for Linux is a Wayland-only fork of [RSCode](https://github.com/rokartur/rscode) with an English interface, privacy-focused defaults and manual updates. The editor and workbench are built in Rust with GPUI. VS Code extensions run in a separate host powered by Bun.

## Changes from upstream RSCode

- **Linux support.** Removed the Windows, macOS and X11 backends from the build. The Debian package targets Ubuntu 24.04 on amd64.
- **Privacy.** Disabled telemetry, crash reporting and experiments by default. Each extension host gets temporary identifiers. Installed extensions can still make network requests.
- **Background requests.** Disabled automatic extension checks and updates, startup recommendations, remote JSON schemas, npm metadata lookups and automatic TypeScript type acquisition by default.
- **Manual updates.** The Debian build checks this fork’s releases only when you ask. It verifies the package checksum, name, version and architecture before requesting installation.
- **Settings.** Replaced user profiles with one set of preferences and shortcuts in `~/.vscode/User/`. On first launch, RSCode copies missing preferences from `~/.rscode/User/` and leaves the originals in place.
- **Projects.** Folder settings, tasks, launch configurations and extension recommendations use only `.vscode/`. Multi-root workspaces keep their own overrides. RSCode extensions stay separate in `~/.rscode/extensions/`.
- **Testing.** Removed the Testing sidebar, results panel, gutter actions and coverage overlays. Tests can still run in the terminal or through **Tasks: Run Test Task**.
- **Startup and Help.** Removed the Welcome page, walkthroughs, Editor Playground and the Help menu’s release notes link. With no editors to restore, RSCode starts with an empty editor area by default.
- **Process Explorer.** Added a draggable title bar, window controls and resize handles when the Wayland desktop leaves the window frame to RSCode.
- **Linux shortcuts.** `Ctrl+Click` opens links in the editor and terminal. `Ctrl++` or `Ctrl+=` zooms in, `Ctrl+-` zooms out and `Ctrl+Numpad0` resets zoom. The editor and terminal remember their own zoom levels across restarts.
- **Terminal.** Bundled Symbols Nerd Font Mono for shell icons, fixed terminal tab icons and kept Split and Kill visible by default with multiple terminals.
- **Interface.** Centered the Command Palette (`Ctrl+Shift+P`), added a new orange app icon, made menus opaque by default and fixed click-to-edit for font fields in Settings.
- **File handling.** Moved file reads, saves and reloads off the UI thread. Closing a tab waits for a pending save and preserves any newer edits.
- **Search and editing.** File search preserves distinct Unicode filenames and names containing line breaks. Search reuses compiled glob patterns, the encoding picker reads at most 64 KiB, and indentation guides handle consecutive blank lines in one pass.

## Latest Linux fixes

The 1.151.0.5.2-privacy release makes manual updates independent of release tag naming, using Debian package versions for validation and comparison. It retains the fixes from 1.151.0.5.1-privacy: safer SQLite recovery, settings and workspace preservation, bounded JSONC/plist parsing and VSIX extraction, Wayland webview startup and origin checks, Linux filename case handling, watcher exclusions, background backups, cached Source Control rows and indexed large-file edit offsets. NVIDIA EGL failures can fall back to Vulkan. Release packaging targets Ubuntu 24.04 amd64 `.deb` only.
