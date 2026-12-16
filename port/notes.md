# RSCode (pure linux edition) build decisions

The Linux fork uses [RSCode 1.151.0.1](https://github.com/rokartur/rscode/releases/tag/v1.151.0.1) as the compatibility baseline for VS Code 1.151.0, runtime resources and selected native fixes. Keep the Wayland workbench, manual updater, English interface and single settings store when porting changes from upstream.

The extension host passes `--no-env-file` to Bun so a workspace cannot configure the host through dotenv files. On Linux, `setpriv` requests a parent-death signal for the host. File watches ignore read-only events and avoid traversing directory symlinks. Terminal output is processed in bounded batches to keep keyboard input responsive.

The Linux workbench uses GPUI’s Linux backend directly. The only graphical backend is Wayland. GPUI exposes the compositor’s active XKB keymap on the UI thread. The editor uses this map for layout detection and the desktop portal for global shortcuts. The smoke runner disables XWayland to catch fallback dependencies. The English UI uses built-in strings and default extension messages. The application preserves programming-language and text encoding support.

The extension host in `native/crates/exthost/src/session.rs::init_data` uses temporary identifiers and a fixed first-session date. The registry in `native/crates/config/src/registry.rs::Registry::insert` sets privacy defaults for the editor and built-in extensions. Third-party extensions have their own storage and networking.

Debian packaging follows VS Code’s Linux desktop and MIME integration and Tauri’s application layout under `/usr/lib`. The Linux update service follows [VS Code’s explicit check](https://github.com/microsoft/vscode/blob/1.151.0/src/vs/platform/update/electron-main/updateService.linux.ts) and [Tauri’s verification before installation](https://github.com/tauri-apps/plugins-workspace/blob/v2/plugins/updater/src/updater.rs). The fork uses the [GitHub release asset digest](https://docs.github.com/en/rest/releases/releases#get-the-latest-release), Debian version ordering and desktop authorization for APT. No unattended check or install runs. The digest depends on GitHub and repository security.

File search uses NUL-delimited ripgrep paths on Linux. Fuzzy matching compares Unicode-normalized text, while glob matching and file operations use the original path. Text search keeps its newline-delimited JSON stream.

The text editor reads and decodes files on the background executor. A read that takes longer than the one-millisecond fast path leaves a loading tab in place. Navigation waits for that tab to resolve. Disk saves use immutable line snapshots and serialize writes by path. Watcher reloads check the model identity, version and encoding before applying a result. The encoding picker samples at most 64 KiB.

A confirmed Debian installation stays exclusive until APT returns, even if the user changes the update setting. A failed install respects the latest preference. After success, the editor asks for a manual restart and blocks further installs until then.

On Linux, Ctrl+Click opens links and Alt+Click adds cursors. Setting `editor.multiCursorModifier` to `ctrlCmd` swaps them. Editors honor language overrides and the terminal uses the global setting. GPUI’s platform modifier is Super. Shell shortcuts keep Ctrl+A and Ctrl+C, Alt sends an escape prefix, and Shift forces text selection in mouse-reporting terminals.

The workbench zoom commands change terminal text when the terminal has focus and editor text otherwise. Each keeps its own zoom level relative to the configured font size. The application stores both levels globally and restores them across restarts. A reset removes only the focused level. Zooming leaves user and project font settings unchanged.

Linux defaults `workbench.modernUIFrostedGlass` to false for solid menus, the Command Palette and other pop-ups. Users can turn the effect back on in Settings.

RSCode has one global user configuration. The default preferences directory is `~/.vscode/User/`. On the first run, `native/crates/app/src/user_paths.rs` copies missing preferences from the previous default user directory and preserves existing files. Named profiles stay on disk and are no longer selected. An explicit `--user-data-dir` keeps its own User directory.

Folder settings, tasks, launch configurations, MCP files and extension recommendations use only `.vscode/`. Multi-root workspace files keep their own settings. The extension host retains the configuration protocol's empty application layer and uses one user extension index. RSCode's default extension directory stays at `~/.rscode/extensions/`, separate from VS Code's installation.

RSCode runs project tests through terminal commands and tasks. The workbench has no test controller, Test Explorer, results panel, test peek or coverage decorations. Extension views targeting the removed Testing container are skipped so they cannot appear in Explorer. The extension host keeps the upstream RPC identifiers in their assigned slots for protocol compatibility. Testing requests receive the session's default empty reply.
