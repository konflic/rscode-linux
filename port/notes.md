# RSCode (pure linux edition) build decisions

The Linux workbench uses GPUI’s Linux backend directly. X11 and Wayland share the same editor. The English UI uses built-in strings and default extension messages. The application preserves programming-language and text encoding support.

The extension host in `native/crates/exthost/src/session.rs::init_data` uses temporary identifiers and a fixed first-session date. The registry in `native/crates/config/src/registry.rs::Registry::insert` sets privacy defaults for the editor and built-in extensions. Third-party extensions have their own storage and networking.

Debian packaging follows VS Code’s Linux desktop and MIME integration and Tauri’s application layout under `/usr/lib`. The Linux update service follows [VS Code’s explicit check](https://github.com/microsoft/vscode/blob/1.150.0/src/vs/platform/update/electron-main/updateService.linux.ts) and [Tauri’s verification before installation](https://github.com/tauri-apps/plugins-workspace/blob/v2/plugins/updater/src/updater.rs). The fork uses the [GitHub release asset digest](https://docs.github.com/en/rest/releases/releases#get-the-latest-release), Debian version ordering and desktop authorization for APT. No unattended check or install runs. The digest depends on GitHub and repository security.
