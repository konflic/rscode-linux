# RSCode (pure linux edition) build decisions

The Linux workbench uses GPUI’s Linux backend directly. The only graphical backend is Wayland. GPUI exposes the compositor’s active XKB keymap on the UI thread. The editor uses this map for layout detection and the desktop portal for global shortcuts. The smoke runner disables XWayland to catch fallback dependencies. The English UI uses built-in strings and default extension messages. The application preserves programming-language and text encoding support.

The extension host in `native/crates/exthost/src/session.rs::init_data` uses temporary identifiers and a fixed first-session date. The registry in `native/crates/config/src/registry.rs::Registry::insert` sets privacy defaults for the editor and built-in extensions. Third-party extensions have their own storage and networking.

Debian packaging follows VS Code’s Linux desktop and MIME integration and Tauri’s application layout under `/usr/lib`. The Linux update service follows [VS Code’s explicit check](https://github.com/microsoft/vscode/blob/1.150.0/src/vs/platform/update/electron-main/updateService.linux.ts) and [Tauri’s verification before installation](https://github.com/tauri-apps/plugins-workspace/blob/v2/plugins/updater/src/updater.rs). The fork uses the [GitHub release asset digest](https://docs.github.com/en/rest/releases/releases#get-the-latest-release), Debian version ordering and desktop authorization for APT. No unattended check or install runs. The digest depends on GitHub and repository security.

File search uses NUL-delimited ripgrep paths on Linux. Fuzzy matching compares Unicode-normalized text, while glob matching and file operations use the original path. Text search keeps its newline-delimited JSON stream.

The text editor reads and decodes files on the background executor. A read that takes longer than the one-millisecond fast path leaves a loading tab in place. Navigation waits for that tab to resolve. Disk saves use immutable line snapshots and serialize writes by path. Watcher reloads check the model identity, version and encoding before applying a result. The encoding picker samples at most 64 KiB.

A confirmed Debian installation stays exclusive until APT returns, even if the user changes the update setting. A failed install respects the latest preference. After success, the editor asks for a manual restart and blocks further installs until then.
